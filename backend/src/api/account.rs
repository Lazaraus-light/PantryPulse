use axum::{
    extract::State,
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    api::foods::food_key_scope,
    audit::write_audit_log,
    auth::{find_user_by_id, verify_password, AuthenticatedUser},
    crypto::KeyScope,
    data_keys::create_key,
    error::{AppError, ErrorResponse},
    health_consent::{self, HealthConsentStatus, UpdateHealthConsentRequest},
    rate_limit::enforce_rate_limit,
    state::AppState,
};

const MAX_IMPORT_SECTION_ITEMS: usize = 10_000;
const MAX_IMPORT_TOTAL_ITEMS: usize = 50_000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/export", get(export_account))
        .route("/import", post(import_account))
        .route("/health-consent", get(get_health_consent).put(update_health_consent))
        .route("/", delete(delete_account))
}

#[utoipa::path(
    get,
    path = "/api/account/health-consent",
    tag = "account",
    responses((status = 200, body = HealthConsentStatus), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_health_consent(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<HealthConsentStatus>, AppError> {
    Ok(Json(health_consent::consent_status(&state, auth.user.id).await?))
}

/// Give (`consent: true`) or withdraw (`consent: false`) consent to health data
/// processing. Withdrawing revokes phone-sync tokens and schedules removal of
/// all registered health data 48 hours later; consenting again before then
/// cancels the removal.
#[utoipa::path(
    put,
    path = "/api/account/health-consent",
    tag = "account",
    request_body = UpdateHealthConsentRequest,
    responses((status = 200, body = HealthConsentStatus), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_health_consent(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<UpdateHealthConsentRequest>,
) -> Result<Json<HealthConsentStatus>, AppError> {
    Ok(Json(health_consent::set_consent(&state, auth.user.id, payload.consent).await?))
}

#[derive(Deserialize, ToSchema)]
pub struct DeleteAccountRequest {
    pub password: String,
    pub confirmation: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ImportAccountRequest {
    pub export: Value,
}

#[derive(Serialize, ToSchema)]
pub struct ImportAccountResponse {
    pub imported: BTreeMap<String, usize>,
    pub skipped: Vec<String>,
}

#[derive(Default)]
struct ImportReport {
    imported: BTreeMap<String, usize>,
    skipped: Vec<String>,
}

impl ImportReport {
    fn imported(&mut self, section: &str) {
        *self.imported.entry(section.to_string()).or_insert(0) += 1;
    }

    fn skipped(&mut self, section: &str, reason: &str) {
        self.skipped.push(format!("{section}: {reason}"));
    }
}

#[derive(Default)]
struct ImportIdMaps {
    households: HashMap<Uuid, Uuid>,
    foods: HashMap<Uuid, Uuid>,
    pantry_items: HashMap<Uuid, Uuid>,
    recipes: HashMap<Uuid, Uuid>,
    shopping_lists: HashMap<Uuid, Uuid>,
    /// Old challenge id to the new one and its household.
    challenges: HashMap<Uuid, (Uuid, Uuid)>,
}

#[utoipa::path(
    get,
    path = "/api/account/export",
    tag = "account",
    responses((status = 200, description = "Account data export"), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn export_account(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Value>, AppError> {
    enforce_rate_limit(
        &state,
        "account.export.user",
        &auth.user.id.to_string(),
        state.config.account_export_rate_limit_attempts,
    )
    .await?;

    let user_id = auth.user.id;
    let export = json!({
        "format": "pantrypulse.account_export.v1",
        "exported_at": Utc::now(),
        "user": auth.user,
        "data": {
            "foods": export_foods(&state, user_id).await?,
            "favorite_foods": export_food_favorites(&state, user_id).await?,
            "meal_logs": export_meal_logs(&state, user_id).await?,
            "planned_meals": export_planned_meals(&state, user_id).await?,
            "recipe_leftovers": export_recipe_leftovers(&state, user_id).await?,
            "goals": export_goals(&state, user_id).await?,
            "health_connections": export_health_connections(&state, user_id).await?,
            "health_samples": export_health_samples(&state, user_id).await?,
            "health_bridge_tokens": export_health_bridge_tokens(&state, user_id).await?,
            "food_entry_drafts": export_food_entry_drafts(&state, user_id).await?,
            "household_memberships": export_household_memberships(&state, user_id).await?,
            "household_shared_meals_created": export_household_shared_meals(&state, user_id).await?,
            "household_recipes_created": export_household_recipes(&state, user_id).await?,
            "household_challenges_created": export_household_challenges(&state, user_id).await?,
            "household_challenge_checkins": export_household_challenge_checkins(&state, user_id).await?,
            "shopping_lists": export_shopping_lists(&state, user_id).await?,
            "pantry_items": export_pantry_items(&state, user_id).await?,
            "recipes": export_recipes(&state, user_id).await?,
            "audit_log_references": export_audit_logs(&state, user_id).await?
        },
        "security_notes": {
            "health_bridge_tokens": "Raw bridge token secrets are not included. Revoke or recreate bridge tokens from Settings > Devices."
        }
    });

    Ok(Json(export))
}

#[utoipa::path(
    post,
    path = "/api/account/import",
    tag = "account",
    request_body = ImportAccountRequest,
    responses((status = 200, body = ImportAccountResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn import_account(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<ImportAccountRequest>,
) -> Result<Json<ImportAccountResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "account.import.user",
        &auth.user.id.to_string(),
        state.config.account_import_rate_limit_attempts,
    )
    .await?;

    let format = payload
        .export
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if format != "pantrypulse.account_export.v1" {
        return Err(AppError::bad_request(
            "account import must use pantrypulse.account_export.v1",
        ));
    }
    let data = payload
        .export
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(|| AppError::bad_request("account import data is missing"))?;
    validate_import_section_counts(data)?;

    let mut tx = state.pool.begin().await?;
    let mut report = ImportReport::default();
    let mut maps = ImportIdMaps::default();
    let user_id = auth.user.id;

    import_households(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_foods(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_food_favorites(&mut tx, user_id, data, &maps, &mut report).await?;
    import_goals(&state, &mut tx, user_id, data, &mut report).await?;
    import_meal_logs(&state, &mut tx, user_id, data, &maps, &mut report).await?;
    if health_consent::has_consent(&state, user_id).await? {
        import_health_connections(&state, &mut tx, user_id, data, &mut report).await?;
        import_health_samples(&state, &mut tx, user_id, data, &mut report).await?;
    } else {
        for section_name in ["health_connections", "health_samples"] {
            if !section(data, section_name).is_empty() {
                report.skipped(section_name, "health data consent is required to import health data");
            }
        }
    }
    import_food_entry_drafts(&state, &mut tx, user_id, data, &mut report).await?;
    import_recipes(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_planned_meals(&state, &mut tx, user_id, data, &maps, &mut report).await?;
    import_recipe_leftovers(&state, &mut tx, user_id, data, &maps, &mut report).await?;
    import_pantry_items(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_shopping_lists(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_household_shared_meals(&state, &mut tx, user_id, data, &maps, &mut report).await?;
    import_household_recipes(&state, &mut tx, user_id, data, &maps, &mut report).await?;
    import_household_challenges(&state, &mut tx, user_id, data, &mut maps, &mut report).await?;
    import_household_challenge_checkins(&state, &mut tx, user_id, data, &maps, &mut report).await?;

    if !section(data, "health_bridge_tokens").is_empty() {
        report.skipped(
            "health_bridge_tokens",
            "bridge token secrets are intentionally not exported and must be recreated",
        );
    }
    if !section(data, "audit_log_references").is_empty() {
        report.skipped(
            "audit_log_references",
            "audit log references are historical security records and are not restored",
        );
    }

    tx.commit().await?;
    Ok(Json(ImportAccountResponse {
        imported: report.imported,
        skipped: report.skipped,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/account",
    tag = "account",
    request_body = DeleteAccountRequest,
    responses((status = 204), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_account(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<DeleteAccountRequest>,
) -> Result<StatusCode, AppError> {
    if payload.confirmation.trim() != "DELETE" {
        return Err(AppError::bad_request("confirmation must be DELETE"));
    }
    let user = find_user_by_id(&state, auth.user.id).await?;
    if !verify_password(&payload.password, &user.password_hash)? {
        return Err(AppError::unauthorized("password did not match"));
    }

    let mut tx = state.pool.begin().await?;
    let household_ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT household_id FROM household_members WHERE user_id = $1",
    )
    .bind(auth.user.id)
    .fetch_all(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM foods WHERE owner_user_id = $1 AND visibility = 'local'")
        .bind(auth.user.id)
        .execute(&mut *tx)
        .await?;

    let deleted = sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(auth.user.id)
        .execute(&mut *tx)
        .await?;

    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found("account was not found"));
    }

    let mut removed_households = Vec::new();
    if !household_ids.is_empty() {
        // Foods would otherwise stay behind without a household, and without
        // the household's key nobody could read them.
        sqlx::query(
            r#"
            DELETE FROM foods f
            WHERE f.household_id = ANY($1)
              AND f.visibility = 'household'
              AND NOT EXISTS (
                SELECT 1 FROM household_members hm WHERE hm.household_id = f.household_id
              )
            "#,
        )
        .bind(&household_ids)
        .execute(&mut *tx)
        .await?;
        removed_households = sqlx::query_scalar::<_, Uuid>(
            r#"
            DELETE FROM households h
            WHERE h.id = ANY($1)
              AND NOT EXISTS (
                SELECT 1 FROM household_members hm WHERE hm.household_id = h.id
              )
            RETURNING h.id
            "#,
        )
        .bind(&household_ids)
        .fetch_all(&mut *tx)
        .await?;
    }

    write_audit_log(
        &mut *tx,
        None,
        "account.deleted",
        json!({ "user_id": auth.user.id }),
    )
    .await?;

    tx.commit().await?;
    // The stored keys are deleted together with the user and households.
    state.crypto.forget(KeyScope::User(auth.user.id));
    for household_id in removed_households {
        state.crypto.forget(KeyScope::Household(household_id));
    }
    Ok(StatusCode::NO_CONTENT)
}

fn validate_import_section_counts(data: &Map<String, Value>) -> Result<(), AppError> {
    let mut total_items = 0usize;
    for (section_name, value) in data {
        let Some(items) = value.as_array() else {
            continue;
        };
        if items.len() > MAX_IMPORT_SECTION_ITEMS {
            return Err(AppError::bad_request(format!(
                "account import section {section_name} has too many items"
            )));
        }
        total_items = total_items.saturating_add(items.len());
    }

    if total_items > MAX_IMPORT_TOTAL_ITEMS {
        return Err(AppError::bad_request(
            "account import has too many total items",
        ));
    }

    Ok(())
}

fn section<'a>(data: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    data.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn uuid_field(value: &Value, key: &str) -> Option<Uuid> {
    value
        .get(key)
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn date_field(value: &Value, key: &str) -> Option<NaiveDate> {
    value
        .get(key)
        .and_then(Value::as_str)
        .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
}

fn datetime_field(value: &Value, key: &str) -> Option<DateTime<Utc>> {
    value
        .get(key)
        .and_then(Value::as_str)
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .map(|value| value.with_timezone(&Utc))
}

fn payload_object(value: &Value, key: &str) -> Option<Value> {
    value.get(key).filter(|payload| payload.is_object()).cloned()
}

fn mapped_uuid(value: &Value, key: &str, map: &HashMap<Uuid, Uuid>) -> Option<Uuid> {
    uuid_field(value, key).and_then(|id| map.get(&id).copied())
}

fn food_visibility(value: &Value, household_id: Option<Uuid>) -> String {
    match string_field(value, "visibility").as_deref() {
        Some("household") if household_id.is_some() => "household".to_string(),
        Some("instance") => "instance".to_string(),
        _ => "local".to_string(),
    }
}

fn private_visibility(value: &Value, household_id: Option<Uuid>) -> String {
    match string_field(value, "visibility").as_deref() {
        Some("household") if household_id.is_some() => "household".to_string(),
        _ => "private".to_string(),
    }
}

fn status_field(value: &Value) -> String {
    match string_field(value, "status").as_deref() {
        Some("archived") => "archived".to_string(),
        Some("depleted") => "depleted".to_string(),
        _ => "active".to_string(),
    }
}

fn planned_status_field(value: &Value) -> String {
    match string_field(value, "status").as_deref() {
        Some("logged") => "logged".to_string(),
        Some("skipped") => "skipped".to_string(),
        Some("cancelled") => "cancelled".to_string(),
        _ => "planned".to_string(),
    }
}

fn leftover_status_field(value: &Value) -> String {
    match string_field(value, "status").as_deref() {
        Some("consumed") => "consumed".to_string(),
        Some("discarded") => "discarded".to_string(),
        _ => "active".to_string(),
    }
}

fn leftover_storage_field(value: &Value) -> String {
    match string_field(value, "storage_location").as_deref() {
        Some("freezer") => "freezer".to_string(),
        Some("pantry") => "pantry".to_string(),
        Some("other") => "other".to_string(),
        _ => "fridge".to_string(),
    }
}

async fn import_households(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "household_memberships") {
        let Some(old_id) = uuid_field(row, "household_id") else {
            report.skipped("household_memberships", "missing household id");
            continue;
        };
        if maps.households.contains_key(&old_id) {
            continue;
        }
        let Some(private) = payload_object(row, "household") else {
            report.skipped("household_memberships", "missing household payload");
            continue;
        };
        if private.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            report.skipped("household_memberships", "missing household name");
            continue;
        }

        let new_id = Uuid::new_v4();
        let key_scope = KeyScope::Household(new_id);
        create_key(&state.crypto, &mut *tx, key_scope).await?;
        let ciphertext = state.crypto.encrypt_json(key_scope, "households.name.v1", &private)?;
        sqlx::query("INSERT INTO households (id, name_ciphertext) VALUES ($1, $2)")
            .bind(new_id)
            .bind(ciphertext)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            "INSERT INTO household_members (household_id, user_id, role) VALUES ($1, $2, 'owner')",
        )
        .bind(new_id)
        .bind(user_id)
        .execute(&mut **tx)
        .await?;

        maps.households.insert(old_id, new_id);
        report.imported("household_memberships");
    }

    Ok(())
}

async fn import_foods(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "foods") {
        let Some(old_id) = uuid_field(row, "id") else {
            report.skipped("foods", "missing food id");
            continue;
        };
        let Some(private) = payload_object(row, "food") else {
            report.skipped("foods", "missing food payload");
            continue;
        };
        if private.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            report.skipped("foods", "missing food name");
            continue;
        }

        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let visibility = food_visibility(row, household_id);
        let barcode_blind_index = private
            .get("barcode")
            .and_then(Value::as_str)
            .map(|barcode| state.crypto.blind_index("foods.barcode.v1", barcode))
            .transpose()?;
        let ciphertext = state.crypto.encrypt_json(
            food_key_scope(user_id, &visibility, household_id),
            "foods.private.v1",
            &private,
        )?;
        let new_id = Uuid::new_v4();

        sqlx::query(
            r#"
            INSERT INTO foods (
              id, owner_user_id, household_id, barcode_blind_index, food_ciphertext,
              source, visibility, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $2)
            "#,
        )
        .bind(new_id)
        .bind(user_id)
        .bind(household_id)
        .bind(barcode_blind_index)
        .bind(ciphertext)
        .bind(string_field(row, "source").unwrap_or_else(|| "import".to_string()))
        .bind(visibility)
        .execute(&mut **tx)
        .await?;

        maps.foods.insert(old_id, new_id);
        report.imported("foods");
    }

    Ok(())
}

async fn import_food_favorites(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "favorite_foods") {
        let Some(food_id) = mapped_uuid(row, "food_id", &maps.foods) else {
            report.skipped("favorite_foods", "food was not restored");
            continue;
        };
        sqlx::query(
            "INSERT INTO food_favorites (user_id, food_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(food_id)
        .execute(&mut **tx)
        .await?;
        report.imported("favorite_foods");
    }

    Ok(())
}

async fn import_goals(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "goals").iter().take(1) {
        let Some(goal) = payload_object(row, "goal") else {
            report.skipped("goals", "missing goal payload");
            continue;
        };
        let ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "goals.current.v1", &goal)?;
        sqlx::query(
            r#"
            INSERT INTO goals (id, user_id, goal_ciphertext)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id)
            DO UPDATE SET goal_ciphertext = EXCLUDED.goal_ciphertext, updated_at = now()
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("goals");
    }

    Ok(())
}

async fn import_meal_logs(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "meal_logs") {
        let Some(entry) = payload_object(row, "entry") else {
            report.skipped("meal_logs", "missing meal payload");
            continue;
        };
        let logged_date = date_field(row, "logged_date")
            .or_else(|| datetime_field(&entry, "logged_at").map(|value| value.date_naive()))
            .unwrap_or_else(|| Utc::now().date_naive());
        let food_id = mapped_uuid(row, "food_id", &maps.foods);
        let ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "meal_logs.entry.v1", &entry)?;
        sqlx::query(
            r#"
            INSERT INTO meal_logs (id, user_id, food_id, logged_date, entry_ciphertext)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(food_id)
        .bind(logged_date)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("meal_logs");
    }

    Ok(())
}

async fn import_health_connections(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "health_connections") {
        let Some(provider_id) = string_field(row, "provider_id") else {
            report.skipped("health_connections", "missing provider id");
            continue;
        };
        let Some(connection) = payload_object(row, "connection") else {
            report.skipped("health_connections", "missing connection payload");
            continue;
        };
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::User(user_id), "health.connections.v1", &connection)?;
        sqlx::query(
            r#"
            INSERT INTO health_connections (
              id, user_id, provider_id, status, last_synced_at, config_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (user_id, provider_id)
            DO UPDATE SET
              status = EXCLUDED.status,
              last_synced_at = EXCLUDED.last_synced_at,
              config_ciphertext = EXCLUDED.config_ciphertext,
              updated_at = now()
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(provider_id)
        .bind(string_field(row, "status").unwrap_or_else(|| "disconnected".to_string()))
        .bind(datetime_field(row, "last_synced_at"))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("health_connections");
    }

    Ok(())
}

async fn import_health_samples(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "health_samples") {
        let Some(provider_id) = string_field(row, "provider_id") else {
            report.skipped("health_samples", "missing provider id");
            continue;
        };
        let Some(sample) = payload_object(row, "sample") else {
            report.skipped("health_samples", "missing sample payload");
            continue;
        };
        let recorded_date = date_field(row, "recorded_date")
            .or_else(|| datetime_field(&sample, "recorded_at").map(|value| value.date_naive()))
            .unwrap_or_else(|| Utc::now().date_naive());
        let ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "health.samples.v1", &sample)?;
        sqlx::query(
            r#"
            INSERT INTO health_samples (
              id, user_id, provider_id, recorded_date, source_sample_id_blind_index, sample_ciphertext
            )
            VALUES ($1, $2, $3, $4, NULL, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(provider_id)
        .bind(recorded_date)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("health_samples");
    }

    Ok(())
}

async fn import_food_entry_drafts(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "food_entry_drafts") {
        let Some(draft) = payload_object(row, "draft") else {
            report.skipped("food_entry_drafts", "missing draft payload");
            continue;
        };
        let ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "food_entry_drafts.v1", &draft)?;
        sqlx::query(
            r#"
            INSERT INTO food_entry_drafts (id, user_id, source, status, draft_ciphertext)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(string_field(row, "source").unwrap_or_else(|| "import".to_string()))
        .bind(string_field(row, "status").unwrap_or_else(|| "pending".to_string()))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("food_entry_drafts");
    }

    Ok(())
}

fn remap_recipe_food_ids(recipe: &mut Value, maps: &ImportIdMaps) {
    let Some(ingredients) = recipe.get_mut("ingredients").and_then(Value::as_array_mut) else {
        return;
    };
    for ingredient in ingredients {
        let Some(object) = ingredient.as_object_mut() else {
            continue;
        };
        let Some(old_id) = object
            .get("food_id")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
        else {
            continue;
        };
        match maps.foods.get(&old_id) {
            Some(new_id) => {
                object.insert("food_id".to_string(), json!(new_id));
            }
            None => {
                object.insert("food_id".to_string(), Value::Null);
            }
        }
    }
}

async fn import_recipes(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "recipes") {
        let Some(old_id) = uuid_field(row, "id") else {
            report.skipped("recipes", "missing recipe id");
            continue;
        };
        let Some(mut recipe) = payload_object(row, "recipe") else {
            report.skipped("recipes", "missing recipe payload");
            continue;
        };
        if recipe.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            report.skipped("recipes", "missing recipe name");
            continue;
        }
        remap_recipe_food_ids(&mut recipe, maps);

        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let visibility = private_visibility(row, household_id);
        let ciphertext = state.crypto.encrypt_json(KeyScope::shared(user_id, &visibility, household_id), "recipes.recipe.v1", &recipe)?;
        let new_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO recipes (
              id, user_id, household_id, visibility, status, recipe_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(new_id)
        .bind(user_id)
        .bind(household_id)
        .bind(visibility)
        .bind(status_field(row))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;

        maps.recipes.insert(old_id, new_id);
        report.imported("recipes");
    }

    Ok(())
}

async fn import_planned_meals(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "planned_meals") {
        let Some(plan) = payload_object(row, "plan") else {
            report.skipped("planned_meals", "missing planned meal payload");
            continue;
        };
        let food_id = mapped_uuid(row, "food_id", &maps.foods);
        let recipe_id = mapped_uuid(row, "recipe_id", &maps.recipes);
        if food_id.is_none() && recipe_id.is_none() {
            report.skipped("planned_meals", "food or recipe was not restored");
            continue;
        }
        if food_id.is_some() && recipe_id.is_some() {
            report.skipped("planned_meals", "planned meal had multiple sources");
            continue;
        }
        let planned_date = date_field(row, "planned_date").unwrap_or_else(|| Utc::now().date_naive());
        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "planned_meals.plan.v1", &plan)?;

        sqlx::query(
            r#"
            INSERT INTO planned_meals (
              id, user_id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(household_id)
        .bind(food_id)
        .bind(recipe_id)
        .bind(planned_date)
        .bind(planned_status_field(row))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("planned_meals");
    }

    Ok(())
}

async fn import_recipe_leftovers(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "recipe_leftovers") {
        let Some(leftover) = payload_object(row, "leftover") else {
            report.skipped("recipe_leftovers", "missing leftover payload");
            continue;
        };
        if leftover
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            report.skipped("recipe_leftovers", "missing leftover title");
            continue;
        }

        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let recipe_id = mapped_uuid(row, "recipe_id", &maps.recipes);
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::User(user_id), "recipe_leftovers.leftover.v1", &leftover)?;

        sqlx::query(
            r#"
            INSERT INTO recipe_leftovers (
              id, user_id, household_id, recipe_id, storage_location, status, expires_on, leftover_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(household_id)
        .bind(recipe_id)
        .bind(leftover_storage_field(row))
        .bind(leftover_status_field(row))
        .bind(date_field(row, "expires_on"))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("recipe_leftovers");
    }

    Ok(())
}

async fn import_pantry_items(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "pantry_items") {
        let Some(old_id) = uuid_field(row, "id") else {
            report.skipped("pantry_items", "missing pantry item id");
            continue;
        };
        let Some(private) = payload_object(row, "item") else {
            report.skipped("pantry_items", "missing pantry item payload");
            continue;
        };
        if private.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            report.skipped("pantry_items", "missing pantry item name");
            continue;
        }
        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let visibility = private_visibility(row, household_id);
        let food_id = mapped_uuid(row, "food_id", &maps.foods);
        let ciphertext = state.crypto.encrypt_json(KeyScope::shared(user_id, &visibility, household_id), "pantry_items.item.v1", &private)?;
        let new_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO pantry_items (
              id, user_id, household_id, food_id, visibility, status, expires_on, item_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(new_id)
        .bind(user_id)
        .bind(household_id)
        .bind(food_id)
        .bind(visibility)
        .bind(status_field(row))
        .bind(date_field(row, "expires_on"))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;

        maps.pantry_items.insert(old_id, new_id);
        report.imported("pantry_items");
    }

    Ok(())
}

async fn import_shopping_lists(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "shopping_lists") {
        let Some(old_id) = uuid_field(row, "id") else {
            report.skipped("shopping_lists", "missing shopping list id");
            continue;
        };
        let Some(private) = payload_object(row, "list") else {
            report.skipped("shopping_lists", "missing shopping list payload");
            continue;
        };
        if private.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
            report.skipped("shopping_lists", "missing shopping list name");
            continue;
        }

        let household_id = mapped_uuid(row, "household_id", &maps.households);
        let visibility = private_visibility(row, household_id);
        let key_scope = KeyScope::shared(user_id, &visibility, household_id);
        let ciphertext = state
            .crypto
            .encrypt_json(key_scope, "shopping_lists.list.v1", &private)?;
        let new_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO shopping_lists (
              id, user_id, household_id, visibility, status, list_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(new_id)
        .bind(user_id)
        .bind(household_id)
        .bind(visibility)
        .bind(status_field(row))
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        maps.shopping_lists.insert(old_id, new_id);
        report.imported("shopping_lists");

        for item in row.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            let Some(private) = payload_object(item, "item") else {
                report.skipped("shopping_list_items", "missing shopping item payload");
                continue;
            };
            if private.get("name").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
                report.skipped("shopping_list_items", "missing shopping item name");
                continue;
            }
            let ciphertext = state
                .crypto
                .encrypt_json(key_scope, "shopping_lists.item.v1", &private)?;
            sqlx::query(
                r#"
                INSERT INTO shopping_list_items (
                  id, shopping_list_id, food_id, checked, source, pantry_item_id, recipe_id, item_ciphertext
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(new_id)
            .bind(mapped_uuid(item, "food_id", &maps.foods))
            .bind(item.get("checked").and_then(Value::as_bool).unwrap_or(false))
            .bind(string_field(item, "source").unwrap_or_else(|| "manual".to_string()))
            .bind(mapped_uuid(item, "pantry_item_id", &maps.pantry_items))
            .bind(mapped_uuid(item, "recipe_id", &maps.recipes))
            .bind(ciphertext)
            .execute(&mut **tx)
            .await?;
            report.imported("shopping_list_items");
        }
    }

    Ok(())
}

async fn import_household_shared_meals(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "household_shared_meals_created") {
        let Some(household_id) = mapped_uuid(row, "household_id", &maps.households) else {
            report.skipped("household_shared_meals_created", "household was not restored");
            continue;
        };
        let Some(meal) = payload_object(row, "meal") else {
            report.skipped("household_shared_meals_created", "missing shared meal payload");
            continue;
        };
        let meal_date = date_field(row, "meal_date")
            .or_else(|| datetime_field(&meal, "served_at").map(|value| value.date_naive()))
            .unwrap_or_else(|| Utc::now().date_naive());
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::Household(household_id), "household_shared_meals.v1", &meal)?;
        sqlx::query(
            r#"
            INSERT INTO household_shared_meals (
              id, household_id, created_by, meal_date, meal_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(household_id)
        .bind(user_id)
        .bind(meal_date)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("household_shared_meals_created");
    }

    Ok(())
}

async fn import_household_recipes(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "household_recipes_created") {
        let Some(household_id) = mapped_uuid(row, "household_id", &maps.households) else {
            report.skipped("household_recipes_created", "household was not restored");
            continue;
        };
        let Some(recipe) = payload_object(row, "recipe") else {
            report.skipped("household_recipes_created", "missing household recipe payload");
            continue;
        };
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::Household(household_id), "household_recipes.v1", &recipe)?;
        sqlx::query(
            r#"
            INSERT INTO household_recipes (
              id, household_id, created_by, recipe_ciphertext
            )
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(household_id)
        .bind(user_id)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("household_recipes_created");
    }

    Ok(())
}

async fn import_household_challenges(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &mut ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "household_challenges_created") {
        let Some(old_id) = uuid_field(row, "id") else {
            report.skipped("household_challenges_created", "missing challenge id");
            continue;
        };
        let Some(household_id) = mapped_uuid(row, "household_id", &maps.households) else {
            report.skipped("household_challenges_created", "household was not restored");
            continue;
        };
        let Some(challenge) = payload_object(row, "challenge") else {
            report.skipped("household_challenges_created", "missing challenge payload");
            continue;
        };
        let Some(start_date) = date_field(row, "start_date") else {
            report.skipped("household_challenges_created", "missing start date");
            continue;
        };
        let Some(end_date) = date_field(row, "end_date") else {
            report.skipped("household_challenges_created", "missing end date");
            continue;
        };
        let Some(target_value) = row.get("target_value").and_then(Value::as_f64) else {
            report.skipped("household_challenges_created", "missing target value");
            continue;
        };
        let Some(metric) = string_field(row, "metric") else {
            report.skipped("household_challenges_created", "missing metric");
            continue;
        };
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::Household(household_id), "household_challenges.v1", &challenge)?;
        let new_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO household_challenges (
              id, household_id, created_by, metric, start_date, end_date, target_value, challenge_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(new_id)
        .bind(household_id)
        .bind(user_id)
        .bind(metric)
        .bind(start_date)
        .bind(end_date)
        .bind(target_value)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;

        maps.challenges.insert(old_id, (new_id, household_id));
        report.imported("household_challenges_created");
    }

    Ok(())
}

async fn import_household_challenge_checkins(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    data: &Map<String, Value>,
    maps: &ImportIdMaps,
    report: &mut ImportReport,
) -> Result<(), AppError> {
    for row in section(data, "household_challenge_checkins") {
        let Some((challenge_id, household_id)) =
            uuid_field(row, "challenge_id").and_then(|id| maps.challenges.get(&id).copied())
        else {
            report.skipped("household_challenge_checkins", "challenge was not restored");
            continue;
        };
        let Some(value) = payload_object(row, "value") else {
            report.skipped("household_challenge_checkins", "missing checkin payload");
            continue;
        };
        let checkin_date = date_field(row, "checkin_date").unwrap_or_else(|| Utc::now().date_naive());
        let ciphertext = state
            .crypto
            .encrypt_json(KeyScope::Household(household_id), "household_challenge_checkins.v1", &value)?;
        sqlx::query(
            r#"
            INSERT INTO household_challenge_checkins (
              id, challenge_id, user_id, checkin_date, value_ciphertext
            )
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (challenge_id, user_id, checkin_date) DO NOTHING
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(challenge_id)
        .bind(user_id)
        .bind(checkin_date)
        .bind(ciphertext)
        .execute(&mut **tx)
        .await?;
        report.imported("household_challenge_checkins");
    }

    Ok(())
}

fn decrypt_payload(state: &AppState, context: &str, ciphertext: &[u8]) -> Result<Value, AppError> {
    Ok(state.crypto.decrypt_json(context, ciphertext)?)
}

#[derive(sqlx::FromRow)]
struct FoodExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    food_ciphertext: Vec<u8>,
    source: String,
    visibility: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_foods(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, FoodExportRow>(
        r#"
        SELECT id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        FROM foods
        WHERE owner_user_id = $1 OR created_by = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "source": row.source,
                "visibility": row.visibility,
                "food": decrypt_payload(state, "foods.private.v1", &row.food_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow, Serialize)]
struct FoodFavoriteExportRow {
    food_id: Uuid,
    created_at: DateTime<Utc>,
}

async fn export_food_favorites(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, FoodFavoriteExportRow>(
        "SELECT food_id, created_at FROM food_favorites WHERE user_id = $1 ORDER BY created_at DESC",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AppError::internal("failed to serialize export"))
}

#[derive(sqlx::FromRow)]
struct MealLogExportRow {
    id: Uuid,
    food_id: Option<Uuid>,
    logged_date: NaiveDate,
    entry_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

async fn export_meal_logs(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, MealLogExportRow>(
        r#"
        SELECT id, food_id, logged_date, entry_ciphertext, created_at
        FROM meal_logs
        WHERE user_id = $1
        ORDER BY logged_date DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "food_id": row.food_id,
                "logged_date": row.logged_date,
                "entry": decrypt_payload(state, "meal_logs.entry.v1", &row.entry_ciphertext)?,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct PlannedMealExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    food_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    planned_date: NaiveDate,
    status: String,
    plan_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_planned_meals(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, PlannedMealExportRow>(
        r#"
        SELECT
          id, household_id, food_id, recipe_id, planned_date, status,
          plan_ciphertext, created_at, updated_at
        FROM planned_meals
        WHERE user_id = $1
        ORDER BY planned_date DESC, updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "food_id": row.food_id,
                "recipe_id": row.recipe_id,
                "planned_date": row.planned_date,
                "status": row.status,
                "plan": decrypt_payload(state, "planned_meals.plan.v1", &row.plan_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct RecipeLeftoverExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    storage_location: String,
    status: String,
    expires_on: Option<NaiveDate>,
    leftover_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_recipe_leftovers(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, RecipeLeftoverExportRow>(
        r#"
        SELECT
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        FROM recipe_leftovers
        WHERE user_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "recipe_id": row.recipe_id,
                "storage_location": row.storage_location,
                "status": row.status,
                "expires_on": row.expires_on,
                "leftover": decrypt_payload(state, "recipe_leftovers.leftover.v1", &row.leftover_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct GoalExportRow {
    id: Uuid,
    goal_ciphertext: Vec<u8>,
    updated_at: DateTime<Utc>,
}

async fn export_goals(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, GoalExportRow>(
        "SELECT id, goal_ciphertext, updated_at FROM goals WHERE user_id = $1 ORDER BY updated_at DESC",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "goal": decrypt_payload(state, "goals.current.v1", &row.goal_ciphertext)?,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HealthConnectionExportRow {
    id: Uuid,
    provider_id: String,
    status: String,
    last_synced_at: Option<DateTime<Utc>>,
    config_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_health_connections(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HealthConnectionExportRow>(
        r#"
        SELECT id, provider_id, status, last_synced_at, config_ciphertext, created_at, updated_at
        FROM health_connections
        WHERE user_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "provider_id": row.provider_id,
                "status": row.status,
                "last_synced_at": row.last_synced_at,
                "connection": decrypt_payload(state, "health.connections.v1", &row.config_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HealthSampleExportRow {
    id: Uuid,
    provider_id: String,
    recorded_date: NaiveDate,
    sample_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

async fn export_health_samples(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HealthSampleExportRow>(
        r#"
        SELECT id, provider_id, recorded_date, sample_ciphertext, created_at
        FROM health_samples
        WHERE user_id = $1
        ORDER BY recorded_date DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "provider_id": row.provider_id,
                "recorded_date": row.recorded_date,
                "sample": decrypt_payload(state, "health.samples.v1", &row.sample_ciphertext)?,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HealthBridgeTokenExportRow {
    id: Uuid,
    provider_id: String,
    token_ciphertext: Vec<u8>,
    expires_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

async fn export_health_bridge_tokens(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HealthBridgeTokenExportRow>(
        r#"
        SELECT id, provider_id, token_ciphertext, expires_at, last_used_at, revoked_at, created_at
        FROM health_bridge_tokens
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "provider_id": row.provider_id,
                "token_metadata": decrypt_payload(state, "health.bridge_tokens.v1", &row.token_ciphertext)?,
                "expires_at": row.expires_at,
                "last_used_at": row.last_used_at,
                "revoked_at": row.revoked_at,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct FoodEntryDraftExportRow {
    id: Uuid,
    source: String,
    status: String,
    draft_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_food_entry_drafts(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, FoodEntryDraftExportRow>(
        r#"
        SELECT id, source, status, draft_ciphertext, created_at, updated_at
        FROM food_entry_drafts
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "source": row.source,
                "status": row.status,
                "draft": decrypt_payload(state, "food_entry_drafts.v1", &row.draft_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HouseholdMembershipExportRow {
    household_id: Uuid,
    name_ciphertext: Vec<u8>,
    role: String,
    joined_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

async fn export_household_memberships(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HouseholdMembershipExportRow>(
        r#"
        SELECT h.id AS household_id, h.name_ciphertext, hm.role, hm.joined_at, h.created_at
        FROM household_members hm
        JOIN households h ON h.id = hm.household_id
        WHERE hm.user_id = $1
        ORDER BY hm.joined_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "household_id": row.household_id,
                "household": decrypt_payload(state, "households.name.v1", &row.name_ciphertext)?,
                "role": row.role,
                "joined_at": row.joined_at,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HouseholdSharedMealExportRow {
    id: Uuid,
    household_id: Uuid,
    meal_date: NaiveDate,
    meal_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

async fn export_household_shared_meals(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HouseholdSharedMealExportRow>(
        r#"
        SELECT id, household_id, meal_date, meal_ciphertext, created_at
        FROM household_shared_meals
        WHERE created_by = $1
        ORDER BY meal_date DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "meal_date": row.meal_date,
                "meal": decrypt_payload(state, "household_shared_meals.v1", &row.meal_ciphertext)?,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HouseholdRecipeExportRow {
    id: Uuid,
    household_id: Uuid,
    recipe_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_household_recipes(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HouseholdRecipeExportRow>(
        r#"
        SELECT id, household_id, recipe_ciphertext, created_at, updated_at
        FROM household_recipes
        WHERE created_by = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "recipe": decrypt_payload(state, "household_recipes.v1", &row.recipe_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HouseholdChallengeExportRow {
    id: Uuid,
    household_id: Uuid,
    metric: String,
    start_date: NaiveDate,
    end_date: NaiveDate,
    target_value: f64,
    challenge_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

async fn export_household_challenges(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HouseholdChallengeExportRow>(
        r#"
        SELECT id, household_id, metric, start_date, end_date, target_value, challenge_ciphertext, created_at
        FROM household_challenges
        WHERE created_by = $1
        ORDER BY start_date DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "metric": row.metric,
                "start_date": row.start_date,
                "end_date": row.end_date,
                "target_value": row.target_value,
                "challenge": decrypt_payload(state, "household_challenges.v1", &row.challenge_ciphertext)?,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct HouseholdChallengeCheckinExportRow {
    id: Uuid,
    challenge_id: Uuid,
    checkin_date: NaiveDate,
    value_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

async fn export_household_challenge_checkins(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, HouseholdChallengeCheckinExportRow>(
        r#"
        SELECT id, challenge_id, checkin_date, value_ciphertext, created_at
        FROM household_challenge_checkins
        WHERE user_id = $1
        ORDER BY checkin_date DESC, created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "challenge_id": row.challenge_id,
                "checkin_date": row.checkin_date,
                "value": decrypt_payload(state, "household_challenge_checkins.v1", &row.value_ciphertext)?,
                "created_at": row.created_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct ShoppingListExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
    status: String,
    list_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ShoppingListItemExportRow {
    id: Uuid,
    food_id: Option<Uuid>,
    checked: bool,
    source: String,
    pantry_item_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    item_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_shopping_lists(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, ShoppingListExportRow>(
        r#"
        SELECT id, household_id, visibility, status, list_ciphertext, created_at, updated_at
        FROM shopping_lists
        WHERE user_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut lists = Vec::with_capacity(rows.len());
    for row in rows {
        let items = sqlx::query_as::<_, ShoppingListItemExportRow>(
            r#"
            SELECT id, food_id, checked, source, pantry_item_id, recipe_id, item_ciphertext, created_at, updated_at
            FROM shopping_list_items
            WHERE shopping_list_id = $1
            ORDER BY updated_at DESC
            "#,
        )
        .bind(row.id)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|item| {
            Ok(json!({
                "id": item.id,
                "food_id": item.food_id,
                "checked": item.checked,
                "source": item.source,
                "pantry_item_id": item.pantry_item_id,
                "recipe_id": item.recipe_id,
                "item": decrypt_payload(state, "shopping_lists.item.v1", &item.item_ciphertext)?,
                "created_at": item.created_at,
                "updated_at": item.updated_at
            }))
        })
        .collect::<Result<Vec<_>, AppError>>()?;

        lists.push(json!({
            "id": row.id,
            "household_id": row.household_id,
            "visibility": row.visibility,
            "status": row.status,
            "list": decrypt_payload(state, "shopping_lists.list.v1", &row.list_ciphertext)?,
            "items": items,
            "created_at": row.created_at,
            "updated_at": row.updated_at
        }));
    }

    Ok(lists)
}

#[derive(sqlx::FromRow)]
struct PantryItemExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    food_id: Option<Uuid>,
    visibility: String,
    status: String,
    expires_on: Option<NaiveDate>,
    item_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_pantry_items(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, PantryItemExportRow>(
        r#"
        SELECT id, household_id, food_id, visibility, status, expires_on, item_ciphertext, created_at, updated_at
        FROM pantry_items
        WHERE user_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "food_id": row.food_id,
                "visibility": row.visibility,
                "status": row.status,
                "expires_on": row.expires_on,
                "item": decrypt_payload(state, "pantry_items.item.v1", &row.item_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct RecipeExportRow {
    id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
    status: String,
    recipe_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn export_recipes(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, RecipeExportRow>(
        r#"
        SELECT id, household_id, visibility, status, recipe_ciphertext, created_at, updated_at
        FROM recipes
        WHERE user_id = $1
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            Ok(json!({
                "id": row.id,
                "household_id": row.household_id,
                "visibility": row.visibility,
                "status": row.status,
                "recipe": decrypt_payload(state, "recipes.recipe.v1", &row.recipe_ciphertext)?,
                "created_at": row.created_at,
                "updated_at": row.updated_at
            }))
        })
        .collect()
}

#[derive(sqlx::FromRow, Serialize)]
struct AuditLogExportRow {
    id: Uuid,
    action: String,
    metadata: Value,
    created_at: DateTime<Utc>,
}

async fn export_audit_logs(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, AppError> {
    let rows = sqlx::query_as::<_, AuditLogExportRow>(
        r#"
        SELECT id, action, metadata, created_at
        FROM audit_logs
        WHERE actor_user_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| AppError::internal("failed to serialize export"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn import_visibility_does_not_widen_without_mapped_household() {
        let row = json!({ "visibility": "household" });

        assert_eq!(private_visibility(&row, None), "private");
        assert_eq!(food_visibility(&row, None), "local");

        let household_id = Uuid::new_v4();
        assert_eq!(private_visibility(&row, Some(household_id)), "household");
        assert_eq!(food_visibility(&row, Some(household_id)), "household");
    }

    #[test]
    fn import_status_fields_reject_unknown_values() {
        let unknown = json!({ "status": "admin_only" });

        assert_eq!(status_field(&unknown), "active");
        assert_eq!(planned_status_field(&unknown), "planned");
        assert_eq!(leftover_status_field(&unknown), "active");

        assert_eq!(status_field(&json!({ "status": "depleted" })), "depleted");
        assert_eq!(planned_status_field(&json!({ "status": "skipped" })), "skipped");
        assert_eq!(leftover_status_field(&json!({ "status": "discarded" })), "discarded");
    }

    #[test]
    fn import_leftover_storage_defaults_to_fridge_for_unknown_values() {
        assert_eq!(leftover_storage_field(&json!({ "storage_location": "freezer" })), "freezer");
        assert_eq!(leftover_storage_field(&json!({ "storage_location": "external" })), "fridge");
        assert_eq!(leftover_storage_field(&json!({})), "fridge");
    }

    #[test]
    fn import_section_count_cap_rejects_large_sections() {
        let mut data = Map::new();
        data.insert(
            "foods".to_string(),
            Value::Array(vec![json!({}); MAX_IMPORT_SECTION_ITEMS + 1]),
        );

        let error = validate_import_section_counts(&data)
            .expect_err("oversized import sections should be rejected");

        assert_eq!(error.status, axum::http::StatusCode::BAD_REQUEST);
    }
}
