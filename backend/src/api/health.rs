use std::collections::{BTreeMap, HashMap};

use axum::{
    extract::{FromRequestParts, Path, Query, State},
    http::{header::AUTHORIZATION, request::Parts, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    audit::write_audit_log,
    auth::{find_user_by_id, AuthenticatedUser, UserDto},
    content_digest::VerifiedJson,
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    health::providers::{
        provider_by_id, provider_descriptors, HealthProviderError, HealthSample,
        HealthSampleKind,
    },
    rate_limit::enforce_rate_limit,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
        .route("/providers", get(list_providers))
        .route("/daily", get(daily_summary))
        .route("/trends", get(health_trends))
        .route("/samples", post(create_sample))
        .route("/bridge-tokens", get(list_bridge_tokens).post(create_bridge_token))
        .route("/bridge-tokens/{token_id}", delete(revoke_bridge_token))
        .route("/sync", post(sync_provider))
}

#[derive(Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Serialize, ToSchema)]
pub struct ReadyResponse {
    pub status: String,
    pub database: String,
}

#[derive(Serialize, ToSchema)]
pub struct HealthProviderResponse {
    pub id: String,
    pub display_name: String,
    pub enabled: bool,
    pub configured: bool,
    pub status: String,
    pub connection_mode: String,
    pub supports_sync: bool,
    pub capabilities: Vec<String>,
    pub privacy_note: String,
    pub last_synced_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, IntoParams)]
pub struct DailyHealthQuery {
    pub date: Option<NaiveDate>,
}

#[derive(Deserialize, IntoParams)]
pub struct HealthTrendsQuery {
    pub days: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthSampleDto {
    pub id: Uuid,
    pub provider_id: String,
    pub kind: String,
    pub value: f64,
    pub unit: String,
    pub recorded_at: DateTime<Utc>,
    pub metadata: BTreeMap<String, String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Default, Serialize, ToSchema)]
pub struct HealthDailyTotals {
    pub steps: f64,
    pub calories_burned: f64,
    pub workout_minutes: f64,
    pub sleep_minutes: f64,
    pub latest_weight_kg: Option<f64>,
    pub latest_body_fat_percent: Option<f64>,
}

#[derive(Serialize, ToSchema)]
pub struct DailyHealthResponse {
    pub date: NaiveDate,
    pub totals: HealthDailyTotals,
    pub samples: Vec<HealthSampleDto>,
}

#[derive(Serialize, ToSchema)]
pub struct HealthTrendPoint {
    pub date: NaiveDate,
    pub latest_weight_kg: Option<f64>,
    pub latest_weight_recorded_at: Option<DateTime<Utc>>,
    pub latest_body_fat_percent: Option<f64>,
    pub latest_body_fat_recorded_at: Option<DateTime<Utc>>,
}

#[derive(Default, Serialize, ToSchema)]
pub struct HealthTrendMetricSummary {
    pub latest: Option<f64>,
    pub latest_date: Option<NaiveDate>,
    pub first: Option<f64>,
    pub first_date: Option<NaiveDate>,
    pub change: Option<f64>,
}

#[derive(Serialize, ToSchema)]
pub struct HealthTrendsResponse {
    pub days: i64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub weight: HealthTrendMetricSummary,
    pub body_fat: HealthTrendMetricSummary,
    pub points: Vec<HealthTrendPoint>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateHealthSampleRequest {
    pub provider_id: Option<String>,
    pub source_sample_id: Option<String>,
    pub kind: String,
    pub value: f64,
    pub unit: String,
    pub recorded_at: Option<DateTime<Utc>>,
    pub metadata: Option<BTreeMap<String, String>>,
    /// When true and `source_sample_id` is set, an existing sample with the same
    /// provider and source ID is replaced instead of rejected with 409. Bridges use
    /// this for running daily totals (for example today's steps) that grow during the day.
    #[serde(default)]
    pub replace_existing: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct SyncHealthProviderRequest {
    pub provider_id: String,
}

#[derive(Serialize, ToSchema)]
pub struct SyncHealthProviderResponse {
    pub provider_id: String,
    pub inserted: usize,
    pub skipped: usize,
    pub samples: Vec<HealthSampleDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthBridgeTokenDto {
    pub id: Uuid,
    pub provider_id: String,
    pub label: String,
    pub scopes: Vec<String>,
    pub expires_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateHealthBridgeTokenRequest {
    pub provider_id: Option<String>,
    pub label: Option<String>,
    pub expires_in_days: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct CreateHealthBridgeTokenResponse {
    pub token: String,
    pub bridge_token: HealthBridgeTokenDto,
}

#[derive(Debug, Deserialize, Serialize)]
struct HealthSamplePrivateData {
    kind: String,
    value: f64,
    unit: String,
    recorded_at: DateTime<Utc>,
    metadata: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct HealthConnectionPrivateData {
    capabilities: Vec<String>,
    connection_mode: String,
    last_message: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct HealthBridgeTokenPrivateData {
    label: String,
    scopes: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedHealthSampleRecord {
    id: Uuid,
    provider_id: String,
    sample_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

impl EncryptedHealthSampleRecord {
    fn decrypt(self, state: &AppState) -> Result<HealthSampleDto, AppError> {
        let private: HealthSamplePrivateData = state
            .crypto
            .decrypt_json("health.samples.v1", &self.sample_ciphertext)?;

        Ok(HealthSampleDto {
            id: self.id,
            provider_id: self.provider_id,
            kind: private.kind,
            value: private.value,
            unit: private.unit,
            recorded_at: private.recorded_at,
            metadata: private.metadata,
            created_at: self.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct EncryptedHealthBridgeTokenRecord {
    id: Uuid,
    provider_id: String,
    token_ciphertext: Vec<u8>,
    expires_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl EncryptedHealthBridgeTokenRecord {
    fn decrypt(self, state: &AppState) -> Result<HealthBridgeTokenDto, AppError> {
        let private: HealthBridgeTokenPrivateData = state
            .crypto
            .decrypt_json("health.bridge_tokens.v1", &self.token_ciphertext)?;

        Ok(HealthBridgeTokenDto {
            id: self.id,
            provider_id: self.provider_id,
            label: private.label,
            scopes: private.scopes,
            expires_at: self.expires_at,
            last_used_at: self.last_used_at,
            revoked_at: self.revoked_at,
            created_at: self.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct HealthBridgeTokenAuthRecord {
    id: Uuid,
    user_id: Uuid,
    provider_id: String,
}

#[derive(Clone)]
pub(crate) struct HealthSampleWriter {
    user: UserDto,
    bridge_provider_id: Option<String>,
}

impl FromRequestParts<AppState> for HealthSampleWriter {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(ToOwned::to_owned)
            .ok_or_else(|| AppError::unauthorized("missing authorization header"))?;

        if token.starts_with("pp_hb_") {
            let record = health_bridge_token_auth_record(state, &token).await?;
            sqlx::query("UPDATE health_bridge_tokens SET last_used_at = now() WHERE id = $1")
                .bind(record.id)
                .execute(&state.pool)
                .await?;
            let user = find_user_by_id(state, record.user_id).await?;
            if !user.is_active {
                return Err(AppError::unauthorized("user is not active"));
            }
            return Ok(Self {
                user: user.into(),
                bridge_provider_id: Some(record.provider_id),
            });
        }

        let user = crate::auth::authenticate_session(state, &token).await?;
        Ok(Self {
            user: user.into(),
            bridge_provider_id: None,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/health/live",
    tag = "health",
    responses((status = 200, body = HealthResponse))
)]
pub async fn live() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

#[utoipa::path(
    get,
    path = "/api/health/ready",
    tag = "health",
    responses((status = 200, body = ReadyResponse), (status = 500, body = ErrorResponse))
)]
pub async fn ready(State(state): State<AppState>) -> Result<Json<ReadyResponse>, AppError> {
    sqlx::query("SELECT 1").execute(&state.pool).await?;

    Ok(Json(ReadyResponse {
        status: "ok".to_string(),
        database: "ok".to_string(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/health/providers",
    tag = "health",
    responses((status = 200, body = [HealthProviderResponse]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_providers(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<HealthProviderResponse>>, AppError> {
    let connections: Vec<(String, String, Option<DateTime<Utc>>)> = sqlx::query_as::<
        _,
        (String, String, Option<DateTime<Utc>>),
    >(
        r#"
        SELECT provider_id, status, last_synced_at
        FROM health_connections
        WHERE user_id = $1
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;
    let connection_map: HashMap<_, _> = connections
        .into_iter()
        .map(|(provider_id, status, last_synced_at)| (provider_id, (status, last_synced_at)))
        .collect();

    let providers = provider_descriptors(&state.config)
        .into_iter()
        .map(|provider| {
            let connection = connection_map.get(provider.id);
            HealthProviderResponse {
                id: provider.id.to_string(),
                display_name: provider.display_name.to_string(),
                enabled: provider.enabled,
                configured: provider.configured || connection.is_some(),
                status: connection
                    .map(|(status, _)| status.clone())
                    .unwrap_or_else(|| "available".to_string()),
                connection_mode: provider.connection_mode.to_string(),
                supports_sync: provider.supports_sync,
                capabilities: provider
                    .capabilities
                    .into_iter()
                    .map(ToOwned::to_owned)
                    .collect(),
                privacy_note: provider.privacy_note.to_string(),
                last_synced_at: connection.and_then(|(_, last_synced_at)| last_synced_at.clone()),
            }
        })
        .collect();

    Ok(Json(providers))
}

#[utoipa::path(
    get,
    path = "/api/health/daily",
    tag = "health",
    params(DailyHealthQuery),
    responses((status = 200, body = DailyHealthResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn daily_summary(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<DailyHealthQuery>,
) -> Result<Json<DailyHealthResponse>, AppError> {
    crate::health_consent::require_health_consent(&state, auth.user.id).await?;
    let date = query.date.unwrap_or_else(|| Utc::now().date_naive());
    let rows = sqlx::query_as::<_, EncryptedHealthSampleRecord>(
        r#"
        SELECT id, provider_id, sample_ciphertext, created_at
        FROM health_samples
        WHERE user_id = $1 AND recorded_date = $2
        ORDER BY created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .bind(date)
    .fetch_all(&state.pool)
    .await?;

    let mut samples = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;
    samples.sort_by(|left, right| right.recorded_at.cmp(&left.recorded_at));

    let totals = daily_totals(&samples);
    Ok(Json(DailyHealthResponse {
        date,
        totals,
        samples,
    }))
}

#[utoipa::path(
    get,
    path = "/api/health/trends",
    tag = "health",
    params(HealthTrendsQuery),
    responses((status = 200, body = HealthTrendsResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn health_trends(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<HealthTrendsQuery>,
) -> Result<Json<HealthTrendsResponse>, AppError> {
    crate::health_consent::require_health_consent(&state, auth.user.id).await?;
    let days = query.days.unwrap_or(30).clamp(7, 90);
    let end_date = Utc::now().date_naive();
    let start_date = end_date - Duration::days(days - 1);
    let rows = sqlx::query_as::<_, EncryptedHealthSampleRecord>(
        r#"
        SELECT id, provider_id, sample_ciphertext, created_at
        FROM health_samples
        WHERE user_id = $1
          AND recorded_date >= $2
          AND recorded_date <= $3
        ORDER BY created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .bind(start_date)
    .bind(end_date)
    .fetch_all(&state.pool)
    .await?;

    let samples = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(health_trends_response(
        samples, days, start_date, end_date,
    )))
}

#[utoipa::path(
    post,
    path = "/api/health/samples",
    tag = "health",
    params(("Content-Digest" = Option<String>, Header, description = "SHA-256 of the request body (RFC 9530), for example `sha-256=:<base64>:`. A mismatch is rejected with 400.")),
    request_body = CreateHealthSampleRequest,
    responses((status = 200, body = HealthSampleDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_sample(
    State(state): State<AppState>,
    writer: HealthSampleWriter,
    VerifiedJson(payload): VerifiedJson<CreateHealthSampleRequest>,
) -> Result<Json<HealthSampleDto>, AppError> {
    crate::health_consent::require_health_consent(&state, writer.user.id).await?;
    let sample_scope = if writer.bridge_provider_id.is_some() {
        "health.samples.bridge.user"
    } else {
        "health.samples.manual.user"
    };
    enforce_rate_limit(
        &state,
        sample_scope,
        &writer.user.id.to_string(),
        state.config.health_sample_rate_limit_attempts,
    )
    .await?;

    if payload.value < 0.0 {
        return Err(AppError::bad_request("health sample value cannot be negative"));
    }
    if payload.unit.trim().is_empty() {
        return Err(AppError::bad_request("health sample unit is required"));
    }

    let kind = payload
        .kind
        .parse::<HealthSampleKind>()
        .map_err(provider_error)?;
    let private = HealthSamplePrivateData {
        kind: kind.as_str().to_string(),
        value: payload.value,
        unit: payload.unit.trim().to_string(),
        recorded_at: payload.recorded_at.unwrap_or_else(Utc::now),
        metadata: payload.metadata.unwrap_or_default(),
    };
    let provider_id = payload
        .provider_id
        .unwrap_or_else(|| {
            writer
                .bridge_provider_id
                .clone()
                .unwrap_or_else(|| "manual".to_string())
        });
    if let Some(bridge_provider_id) = writer.bridge_provider_id.as_deref() {
        if provider_id != bridge_provider_id {
            return Err(AppError::forbidden(
                "bridge token is scoped to a different health provider",
            ));
        }
    }

    let sample = insert_health_sample(
        &state,
        writer.user.id,
        &provider_id,
        payload.source_sample_id.as_deref(),
        &private,
        payload.replace_existing.unwrap_or(false),
    )
    .await?
    .ok_or_else(|| AppError::conflict("health sample already exists"))?;

    if let Some(provider) = provider_by_id(&state.config, &provider_id) {
        let descriptor = provider.descriptor();
        if descriptor.enabled && descriptor.id != "mock" {
            upsert_connection(&state, writer.user.id, &descriptor, "connected").await?;
        }
    }

    Ok(Json(sample))
}

#[utoipa::path(
    get,
    path = "/api/health/bridge-tokens",
    tag = "health",
    responses((status = 200, body = [HealthBridgeTokenDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_bridge_tokens(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<HealthBridgeTokenDto>>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedHealthBridgeTokenRecord>(
        r#"
        SELECT id, provider_id, token_ciphertext, expires_at, last_used_at, revoked_at, created_at
        FROM health_bridge_tokens
        WHERE user_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    let tokens = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(tokens))
}

#[utoipa::path(
    post,
    path = "/api/health/bridge-tokens",
    tag = "health",
    request_body = CreateHealthBridgeTokenRequest,
    responses((status = 200, body = CreateHealthBridgeTokenResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_bridge_token(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateHealthBridgeTokenRequest>,
) -> Result<Json<CreateHealthBridgeTokenResponse>, AppError> {
    crate::health_consent::require_health_consent(&state, auth.user.id).await?;
    let provider_id = payload
        .provider_id
        .unwrap_or_else(|| "samsung_health".to_string());
    let provider = provider_by_id(&state.config, &provider_id)
        .ok_or_else(|| AppError::not_found("health provider was not found"))?;
    let descriptor = provider.descriptor();

    if !descriptor.enabled {
        return Err(AppError::forbidden("health provider is disabled"));
    }
    if !descriptor.connection_mode.contains("bridge") {
        return Err(AppError::bad_request(
            "health provider does not support bridge tokens",
        ));
    }

    let expires_in_days = payload.expires_in_days.unwrap_or(180).clamp(1, 365);
    let expires_at = Utc::now() + Duration::days(expires_in_days);
    let label = payload
        .label
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| format!("{} bridge", descriptor.display_name));
    let scopes = vec!["health:samples:write".to_string()];
    let raw_token = generate_bridge_token();
    let token_blind_index = state
        .crypto
        .blind_index("health.bridge_token.v1", &raw_token)?;
    let private = HealthBridgeTokenPrivateData {
        label,
        scopes: scopes.clone(),
    };
    let token_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::User(auth.user.id), "health.bridge_tokens.v1", &private)?;

    let row = sqlx::query_as::<_, EncryptedHealthBridgeTokenRecord>(
        r#"
        INSERT INTO health_bridge_tokens (
            id, user_id, provider_id, token_blind_index, token_ciphertext, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, provider_id, token_ciphertext, expires_at, last_used_at, revoked_at, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(auth.user.id)
    .bind(descriptor.id)
    .bind(token_blind_index)
    .bind(token_ciphertext)
    .bind(expires_at)
    .fetch_one(&state.pool)
    .await?;
    let bridge_token = row.decrypt(&state)?;
    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "health.bridge_token.created",
        serde_json::json!({
            "user_id": auth.user.id,
            "token_id": bridge_token.id,
            "provider_id": bridge_token.provider_id
        }),
    )
    .await?;

    Ok(Json(CreateHealthBridgeTokenResponse {
        token: raw_token,
        bridge_token,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/health/bridge-tokens/{token_id}",
    tag = "health",
    params(("token_id" = Uuid, Path, description = "Bridge token id")),
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn revoke_bridge_token(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(token_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let provider_id = sqlx::query_scalar::<_, String>(
        r#"
        UPDATE health_bridge_tokens
        SET revoked_at = now()
        WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL
        RETURNING provider_id
        "#,
    )
    .bind(token_id)
    .bind(auth.user.id)
    .fetch_optional(&state.pool)
    .await?;

    let Some(provider_id) = provider_id else {
        return Err(AppError::not_found("health bridge token was not found"));
    };

    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "health.bridge_token.revoked",
        serde_json::json!({
            "user_id": auth.user.id,
            "token_id": token_id,
            "provider_id": provider_id
        }),
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/health/sync",
    tag = "health",
    request_body = SyncHealthProviderRequest,
    responses((status = 200, body = SyncHealthProviderResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn sync_provider(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<SyncHealthProviderRequest>,
) -> Result<Json<SyncHealthProviderResponse>, AppError> {
    crate::health_consent::require_health_consent(&state, auth.user.id).await?;
    enforce_rate_limit(
        &state,
        "health.sync.user",
        &auth.user.id.to_string(),
        state.config.health_sync_rate_limit_attempts,
    )
    .await?;

    let provider = provider_by_id(&state.config, &payload.provider_id)
        .ok_or_else(|| AppError::not_found("health provider was not found"))?;
    let descriptor = provider.descriptor();

    if !descriptor.enabled {
        return Err(AppError::forbidden("health provider is disabled"));
    }
    if !descriptor.supports_sync {
        return Err(AppError::bad_request(
            "health provider requires a bridge/import flow",
        ));
    }

    let since = last_sync_time(&state, auth.user.id, descriptor.id)
        .await?
        .unwrap_or_else(|| Utc::now() - Duration::days(7));
    let provider_samples = provider.sync_since(since).await.map_err(provider_error)?;

    let mut inserted = 0;
    let mut skipped = 0;
    let mut samples = Vec::new();
    for sample in provider_samples {
        let private = private_from_provider_sample(&sample);
        if let Some(inserted_sample) = insert_health_sample(
            &state,
            auth.user.id,
            descriptor.id,
            sample.source_sample_id.as_deref(),
            &private,
            false,
        )
        .await?
        {
            inserted += 1;
            samples.push(inserted_sample);
        } else {
            skipped += 1;
        }
    }

    upsert_connection(&state, auth.user.id, &descriptor, "connected").await?;
    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "health.sync",
        serde_json::json!({
            "user_id": auth.user.id,
            "provider_id": descriptor.id,
            "inserted": inserted,
            "skipped": skipped
        }),
    )
    .await?;

    Ok(Json(SyncHealthProviderResponse {
        provider_id: descriptor.id.to_string(),
        inserted,
        skipped,
        samples,
    }))
}

async fn insert_health_sample(
    state: &AppState,
    user_id: Uuid,
    provider_id: &str,
    source_sample_id: Option<&str>,
    private: &HealthSamplePrivateData,
    replace_existing: bool,
) -> Result<Option<HealthSampleDto>, AppError> {
    let sample_ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "health.samples.v1", private)?;
    let source_sample_id_blind_index = match source_sample_id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => Some(source_sample_index(state, user_id, provider_id, value).await?),
        None => None,
    };

    let query = if replace_existing && source_sample_id_blind_index.is_some() {
        r#"
        INSERT INTO health_samples (
            id, user_id, provider_id, recorded_date, source_sample_id_blind_index, sample_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (user_id, provider_id, source_sample_id_blind_index)
            WHERE source_sample_id_blind_index IS NOT NULL
        DO UPDATE SET
            recorded_date = EXCLUDED.recorded_date,
            sample_ciphertext = EXCLUDED.sample_ciphertext
        RETURNING id, provider_id, sample_ciphertext, created_at
        "#
    } else {
        r#"
        INSERT INTO health_samples (
            id, user_id, provider_id, recorded_date, source_sample_id_blind_index, sample_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT DO NOTHING
        RETURNING id, provider_id, sample_ciphertext, created_at
        "#
    };

    let row = sqlx::query_as::<_, EncryptedHealthSampleRecord>(query)
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(provider_id)
    .bind(private.recorded_at.date_naive())
    .bind(source_sample_id_blind_index)
    .bind(sample_ciphertext)
    .fetch_optional(&state.pool)
    .await?;

    row.map(|row| row.decrypt(state)).transpose()
}

/// Lookup value that keeps a sample from being stored twice. The id itself isn't
/// stored, so a value written by an older version can only be brought up to
/// date here, when the phone sends the same sample again.
async fn source_sample_index(
    state: &AppState,
    user_id: Uuid,
    provider_id: &str,
    source_sample_id: &str,
) -> Result<String, AppError> {
    const CONTEXT: &str = "health.source_sample_id.v1";
    let value = format!("{provider_id}:{source_sample_id}");
    let index = state.crypto.blind_index(CONTEXT, &value)?;
    let legacy = state.crypto.legacy_blind_indexes(CONTEXT, &value)?;
    if !legacy.is_empty() {
        sqlx::query(
            r#"
            UPDATE health_samples
            SET source_sample_id_blind_index = $1
            WHERE user_id = $2 AND provider_id = $3 AND source_sample_id_blind_index = ANY($4)
            "#,
        )
        .bind(&index)
        .bind(user_id)
        .bind(provider_id)
        .bind(&legacy)
        .execute(&state.pool)
        .await?;
    }
    Ok(index)
}

async fn last_sync_time(
    state: &AppState,
    user_id: Uuid,
    provider_id: &str,
) -> Result<Option<DateTime<Utc>>, AppError> {
    let last_synced_at: Option<Option<DateTime<Utc>>> =
        sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
            r#"
        SELECT last_synced_at
        FROM health_connections
        WHERE user_id = $1 AND provider_id = $2
        "#,
        )
        .bind(user_id)
        .bind(provider_id)
        .fetch_optional(&state.pool)
        .await?;

    Ok(last_synced_at.flatten())
}

async fn upsert_connection(
    state: &AppState,
    user_id: Uuid,
    descriptor: &crate::health::providers::HealthProviderDescriptor,
    status: &str,
) -> Result<(), AppError> {
    let private = HealthConnectionPrivateData {
        capabilities: descriptor
            .capabilities
            .iter()
            .map(|capability| (*capability).to_string())
            .collect(),
        connection_mode: descriptor.connection_mode.to_string(),
        last_message: "sync completed".to_string(),
    };
    let config_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::User(user_id), "health.connections.v1", &private)?;

    sqlx::query(
        r#"
        INSERT INTO health_connections (
            id, user_id, provider_id, status, last_synced_at, config_ciphertext
        )
        VALUES ($1, $2, $3, $4, now(), $5)
        ON CONFLICT (user_id, provider_id) DO UPDATE SET
            status = EXCLUDED.status,
            last_synced_at = EXCLUDED.last_synced_at,
            config_ciphertext = EXCLUDED.config_ciphertext,
            updated_at = now()
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(descriptor.id)
    .bind(status)
    .bind(config_ciphertext)
    .execute(&state.pool)
    .await?;

    Ok(())
}

fn private_from_provider_sample(sample: &HealthSample) -> HealthSamplePrivateData {
    HealthSamplePrivateData {
        kind: sample.kind.as_str().to_string(),
        value: sample.value,
        unit: sample.unit.clone(),
        recorded_at: sample.recorded_at.clone(),
        metadata: sample.metadata.clone(),
    }
}

fn daily_totals(samples: &[HealthSampleDto]) -> HealthDailyTotals {
    let mut totals = HealthDailyTotals::default();
    let mut latest_weight_at: Option<DateTime<Utc>> = None;
    let mut latest_body_fat_at: Option<DateTime<Utc>> = None;

    for sample in samples {
        match sample.kind.as_str() {
            "steps" => totals.steps += sample.value,
            "calories_burned" => totals.calories_burned += sample.value,
            "workout_minutes" => totals.workout_minutes += sample.value,
            "sleep_minutes" => totals.sleep_minutes += sample.value,
            "weight" => {
                if latest_weight_at
                    .map(|recorded_at| sample.recorded_at.clone() > recorded_at)
                    .unwrap_or(true)
                {
                    latest_weight_at = Some(sample.recorded_at.clone());
                    totals.latest_weight_kg = Some(sample.value);
                }
            }
            "body_fat_percent" => {
                if latest_body_fat_at
                    .map(|recorded_at| sample.recorded_at.clone() > recorded_at)
                    .unwrap_or(true)
                {
                    latest_body_fat_at = Some(sample.recorded_at.clone());
                    totals.latest_body_fat_percent = Some(sample.value);
                }
            }
            _ => {}
        }
    }

    totals
}

#[derive(Default)]
struct HealthTrendDay {
    latest_weight_kg: Option<f64>,
    latest_weight_recorded_at: Option<DateTime<Utc>>,
    latest_body_fat_percent: Option<f64>,
    latest_body_fat_recorded_at: Option<DateTime<Utc>>,
}

fn health_trends_response(
    samples: Vec<HealthSampleDto>,
    days: i64,
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> HealthTrendsResponse {
    let mut by_date: BTreeMap<NaiveDate, HealthTrendDay> = BTreeMap::new();

    for sample in samples {
        let day = by_date.entry(sample.recorded_at.date_naive()).or_default();
        match sample.kind.as_str() {
            "weight" => {
                if day
                    .latest_weight_recorded_at
                    .map(|recorded_at| sample.recorded_at > recorded_at)
                    .unwrap_or(true)
                {
                    day.latest_weight_recorded_at = Some(sample.recorded_at);
                    day.latest_weight_kg = Some(weight_value_kg(sample.value, &sample.unit));
                }
            }
            "body_fat_percent" => {
                if day
                    .latest_body_fat_recorded_at
                    .map(|recorded_at| sample.recorded_at > recorded_at)
                    .unwrap_or(true)
                {
                    day.latest_body_fat_recorded_at = Some(sample.recorded_at);
                    day.latest_body_fat_percent = Some(sample.value);
                }
            }
            _ => {}
        }
    }

    let points: Vec<_> = (0..days)
        .map(|offset| {
            let date = start_date + Duration::days(offset);
            let day = by_date.remove(&date).unwrap_or_default();
            HealthTrendPoint {
                date,
                latest_weight_kg: day.latest_weight_kg,
                latest_weight_recorded_at: day.latest_weight_recorded_at,
                latest_body_fat_percent: day.latest_body_fat_percent,
                latest_body_fat_recorded_at: day.latest_body_fat_recorded_at,
            }
        })
        .collect();

    HealthTrendsResponse {
        days,
        start_date,
        end_date,
        weight: trend_summary(&points, |point| point.latest_weight_kg),
        body_fat: trend_summary(&points, |point| point.latest_body_fat_percent),
        points,
    }
}

fn trend_summary<F>(points: &[HealthTrendPoint], value_for: F) -> HealthTrendMetricSummary
where
    F: Fn(&HealthTrendPoint) -> Option<f64>,
{
    let first = points
        .iter()
        .find_map(|point| value_for(point).map(|value| (point.date, value)));
    let latest = points
        .iter()
        .rev()
        .find_map(|point| value_for(point).map(|value| (point.date, value)));

    HealthTrendMetricSummary {
        latest: latest.map(|(_, value)| value),
        latest_date: latest.map(|(date, _)| date),
        first: first.map(|(_, value)| value),
        first_date: first.map(|(date, _)| date),
        change: first
            .zip(latest)
            .map(|((_, first), (_, latest))| latest - first),
    }
}

fn weight_value_kg(value: f64, unit: &str) -> f64 {
    match unit.trim().to_lowercase().as_str() {
        "lb" | "lbs" => (value * 0.453_592 * 10.0).round() / 10.0,
        _ => value,
    }
}

fn provider_error(error: HealthProviderError) -> AppError {
    match error {
        HealthProviderError::Disabled => AppError::forbidden("health provider is disabled"),
        HealthProviderError::Unauthorized => {
            AppError::unauthorized("health provider authentication failed")
        }
        HealthProviderError::DirectSyncUnsupported => {
            AppError::bad_request("health provider requires a bridge/import flow")
        }
        HealthProviderError::UnsupportedSampleKind(kind) => {
            AppError::bad_request(format!("unsupported health sample kind: {kind}"))
        }
        HealthProviderError::SyncFailed(message) => AppError::bad_request(message),
    }
}

async fn health_bridge_token_auth_record(
    state: &AppState,
    token: &str,
) -> Result<HealthBridgeTokenAuthRecord, AppError> {
    let token_indexes = state.crypto.token_indexes("health.bridge_token.v1", token)?;
    sqlx::query_as::<_, HealthBridgeTokenAuthRecord>(
        r#"
        SELECT id, user_id, provider_id
        FROM health_bridge_tokens
        WHERE token_blind_index = ANY($1)
          AND revoked_at IS NULL
          AND expires_at > now()
        "#,
    )
    .bind(token_indexes)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("invalid or expired health bridge token"))
}

fn generate_bridge_token() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("operating system RNG is unavailable");
    format!("pp_hb_{}", hex::encode(bytes))
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, extract::FromRequestParts, http::Request};
    use base64::{engine::general_purpose::STANDARD, Engine};
    use sha2::{Digest, Sha256};
    use tower::ServiceExt;

    use super::*;
    use crate::{
        auth::{find_user_by_id, UserRecord},
        test_support::{self, delete_test_user, integration_state, test_config},
    };

    #[test]
    fn health_trends_summarize_latest_daily_body_metrics() {
        let start_date = NaiveDate::from_ymd_opt(2026, 5, 18).expect("valid date");
        let end_date = start_date + Duration::days(2);
        let response = health_trends_response(
            vec![
                trend_sample("weight", 180.0, "lbs", start_date, 8),
                trend_sample("weight", 82.0, "kg", start_date + Duration::days(1), 8),
                trend_sample("body_fat_percent", 20.0, "%", start_date, 9),
                trend_sample("body_fat_percent", 19.5, "%", end_date, 9),
            ],
            3,
            start_date,
            end_date,
        );

        assert_eq!(response.points.len(), 3);
        assert_eq!(response.points[0].latest_weight_kg, Some(81.6));
        assert_eq!(response.weight.latest, Some(82.0));
        assert_eq!(response.body_fat.latest, Some(19.5));
        assert!((response.weight.change.unwrap_or_default() - 0.4).abs() < 0.01);
        assert!((response.body_fat.change.unwrap_or_default() + 0.5).abs() < 0.01);
    }

    #[test]
    fn apple_health_descriptor_supports_bridge_tokens() {
        let config = test_config("postgres://pantrypulse:test@localhost/pantrypulse");
        let descriptor = provider_descriptors(&config)
            .into_iter()
            .find(|provider| provider.id == "apple_health")
            .expect("apple health descriptor should exist");

        assert!(descriptor.enabled);
        assert_eq!(descriptor.display_name, "Apple Health");
        assert_eq!(descriptor.connection_mode, "ios_bridge");
        assert!(!descriptor.supports_sync);
        assert!(provider_by_id(&config, "apple_health").is_some());
    }

    #[tokio::test]
    async fn bridge_token_create_list_revoke_and_expire() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let auth = AuthenticatedUser {
            user: user.clone().into(),
        };

        let response = create_bridge_token(
            State(state.clone()),
            auth.clone(),
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("samsung_health".to_string()),
                label: Some("Test phone".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("bridge token should be created")
        .0;

        assert!(response.token.starts_with("pp_hb_"));
        assert_eq!(response.bridge_token.provider_id, "samsung_health");
        assert_eq!(response.bridge_token.label, "Test phone");
        assert_eq!(response.bridge_token.scopes, vec!["health:samples:write"]);

        let tokens = list_bridge_tokens(State(state.clone()), auth.clone())
            .await
            .expect("bridge token list should load")
            .0;
        assert!(tokens.iter().any(|token| token.id == response.bridge_token.id));

        health_bridge_token_auth_record(&state, &response.token)
            .await
            .expect("fresh bridge token should authenticate");

        sqlx::query("UPDATE health_bridge_tokens SET expires_at = now() - interval '1 second' WHERE id = $1")
            .bind(response.bridge_token.id)
            .execute(&state.pool)
            .await
            .expect("test should expire bridge token");
        assert_unauthorized(
            health_bridge_token_auth_record(&state, &response.token).await,
            "expired bridge token should be rejected",
        );

        let second_response = create_bridge_token(
            State(state.clone()),
            auth.clone(),
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("samsung_health".to_string()),
                label: Some("Revoked phone".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("second bridge token should be created")
        .0;
        revoke_bridge_token(
            State(state.clone()),
            auth,
            Path(second_response.bridge_token.id),
        )
        .await
        .expect("bridge token should revoke");
        assert_unauthorized(
            health_bridge_token_auth_record(&state, &second_response.token).await,
            "revoked bridge token should be rejected",
        );

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn bridge_token_can_write_only_scoped_provider_samples() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let auth = AuthenticatedUser {
            user: user.clone().into(),
        };
        let response = create_bridge_token(
            State(state.clone()),
            auth,
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("samsung_health".to_string()),
                label: Some("Scoped phone".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("bridge token should be created")
        .0;

        let writer = bridge_writer_from_token(&state, &response.token).await;
        let wrong_provider = create_sample(
            State(state.clone()),
            writer,
            VerifiedJson(CreateHealthSampleRequest {
                provider_id: Some("garmin".to_string()),
                source_sample_id: Some(format!("wrong-provider-{}", Uuid::new_v4())),
                kind: "steps".to_string(),
                value: 100.0,
                unit: "count".to_string(),
                recorded_at: Some(Utc::now()),
                metadata: None,
                replace_existing: None,
            }),
        )
        .await
        .expect_err("bridge token should not write another provider");
        assert_eq!(wrong_provider.status, StatusCode::FORBIDDEN);

        let writer = bridge_writer_from_token(&state, &response.token).await;
        let sample = create_sample(
            State(state.clone()),
            writer,
            VerifiedJson(CreateHealthSampleRequest {
                provider_id: Some("samsung_health".to_string()),
                source_sample_id: Some(format!("samsung-health-{}", Uuid::new_v4())),
                kind: "steps".to_string(),
                value: 1250.0,
                unit: "count".to_string(),
                recorded_at: Some(Utc::now()),
                metadata: Some(BTreeMap::from([(
                    "test".to_string(),
                    "bridge-token".to_string(),
                )])),
                replace_existing: None,
            }),
        )
        .await
        .expect("bridge token should write scoped provider sample")
        .0;
        assert_eq!(sample.provider_id, "samsung_health");
        assert_eq!(sample.kind, "steps");

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn replace_existing_updates_running_daily_total() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let auth = AuthenticatedUser {
            user: user.clone().into(),
        };
        let response = create_bridge_token(
            State(state.clone()),
            auth,
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("health_connect".to_string()),
                label: Some("Daily totals phone".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("bridge token should be created")
        .0;
        let source_sample_id = format!("health_connect:steps:{}", Uuid::new_v4());
        let request = |value: f64, replace_existing: Option<bool>| CreateHealthSampleRequest {
            provider_id: Some("health_connect".to_string()),
            source_sample_id: Some(source_sample_id.clone()),
            kind: "steps".to_string(),
            value,
            unit: "count".to_string(),
            recorded_at: Some(Utc::now()),
            metadata: None,
            replace_existing,
        };

        let writer = bridge_writer_from_token(&state, &response.token).await;
        let first = create_sample(State(state.clone()), writer, VerifiedJson(request(1200.0, Some(true))))
            .await
            .expect("first daily total should be stored")
            .0;
        assert_eq!(first.value, 1200.0);

        let writer = bridge_writer_from_token(&state, &response.token).await;
        let updated = create_sample(State(state.clone()), writer, VerifiedJson(request(4800.0, Some(true))))
            .await
            .expect("later daily total should replace the earlier one")
            .0;
        assert_eq!(updated.id, first.id);
        assert_eq!(updated.value, 4800.0);

        let writer = bridge_writer_from_token(&state, &response.token).await;
        let duplicate = create_sample(State(state.clone()), writer, VerifiedJson(request(9999.0, None)))
            .await
            .expect_err("without replace_existing a duplicate is still rejected");
        assert_eq!(duplicate.status, StatusCode::CONFLICT);

        let rows: i64 =
            sqlx::query_scalar("SELECT count(*) FROM health_samples WHERE user_id = $1")
                .bind(user.id)
                .fetch_one(&state.pool)
                .await
                .expect("sample count should be readable");
        assert_eq!(rows, 1);

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn a_resent_sample_from_before_the_key_upgrade_is_not_duplicated() {
        let Some(database) = test_support::TestDatabase::create().await else {
            return;
        };
        const OLD_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
        let state = database.state(OLD_KEY, None);
        crate::data_keys::prepare(&state.crypto, &state.pool).await.expect("keys should load");
        let user = insert_test_user(&state).await;
        state.crypto.add_key(Uuid::new_v4(), KeyScope::Legacy, state.crypto.root().bytes().clone());

        let sample = HealthSamplePrivateData {
            kind: "weight".to_string(),
            value: 80.0,
            unit: "kg".to_string(),
            recorded_at: Utc::now(),
            metadata: BTreeMap::new(),
        };
        let insert = |replace| insert_health_sample(&state, user.id, "samsung_health", Some("weight-1"), &sample, replace);
        insert(false).await.expect("sample should insert").expect("sample should be new");
        let old_index =
            crate::crypto::legacy::blind_index(OLD_KEY, "health.source_sample_id.v1", "samsung_health:weight-1");
        sqlx::query("UPDATE health_samples SET source_sample_id_blind_index = $1")
            .bind(&old_index)
            .execute(&state.pool)
            .await
            .expect("index should update");

        assert!(insert(false).await.expect("resend should work").is_none());
        assert!(insert(true).await.expect("replace should work").is_some());
        assert_eq!(sample_count(&state, user.id).await, 1);
        database.remove().await;
    }

    fn manual_sample(value: f64) -> CreateHealthSampleRequest {
        CreateHealthSampleRequest {
            provider_id: Some("manual".to_string()),
            source_sample_id: Some(format!("manual-{}", Uuid::new_v4())),
            kind: "steps".to_string(),
            value,
            unit: "count".to_string(),
            recorded_at: Some(Utc::now()),
            metadata: None,
            replace_existing: None,
        }
    }

    fn session_writer(user: &UserRecord) -> HealthSampleWriter {
        HealthSampleWriter {
            user: user.clone().into(),
            bridge_provider_id: None,
        }
    }

    async fn sample_count(state: &AppState, user_id: Uuid) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM health_samples WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&state.pool)
            .await
            .expect("sample count should be readable")
    }

    #[tokio::test]
    async fn a_sample_that_does_not_match_its_hash_is_not_stored() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let token = create_bridge_token(
            State(state.clone()),
            AuthenticatedUser { user: user.clone().into() },
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("apple_health".to_string()),
                label: None,
                expires_in_days: None,
            }),
        )
        .await
        .expect("bridge token should be created")
        .0
        .token;

        let sent = r#"{"kind":"steps","value":7420,"unit":"count"}"#;
        let digest = format!("sha-256=:{}:", STANDARD.encode(Sha256::digest(sent)));
        for (received, status, stored) in [
            (r#"{"kind":"steps","value":9420,"unit":"count"}"#, StatusCode::BAD_REQUEST, 0),
            (sent, StatusCode::OK, 1),
        ] {
            let request = Request::post("/samples")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .header("content-type", "application/json")
                .header("content-digest", &digest)
                .body(Body::from(received))
                .expect("request should build");
            let response = router().with_state(state.clone()).oneshot(request).await.expect("router should answer");
            assert_eq!(response.status(), status);
            assert_eq!(sample_count(&state, user.id).await, stored);
        }

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn health_data_cannot_be_registered_without_consent() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        crate::health_consent::set_consent(&state, user.id, false).await.unwrap();

        let refused = create_sample(State(state.clone()), session_writer(&user), VerifiedJson(manual_sample(500.0)))
            .await
            .expect_err("samples are refused without consent");
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        let auth = AuthenticatedUser { user: user.clone().into() };
        let daily = daily_summary(State(state.clone()), auth, Query(DailyHealthQuery { date: None })).await;
        assert!(
            matches!(daily, Err(ref error) if error.status == StatusCode::FORBIDDEN),
            "health data can't be viewed without consent"
        );

        let status = crate::health_consent::set_consent(&state, user.id, true).await.unwrap();
        assert!(status.consent);
        assert!(status.purge_after.is_none(), "consenting again cancels the removal");
        let _ = create_sample(State(state.clone()), session_writer(&user), VerifiedJson(manual_sample(500.0)))
            .await
            .expect("samples are accepted after consent");
        assert_eq!(sample_count(&state, user.id).await, 1);

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn withdrawing_consent_revokes_sync_and_removes_data_after_grace_period() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let auth = AuthenticatedUser { user: user.clone().into() };
        let token = create_bridge_token(
            State(state.clone()),
            auth,
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("health_connect".to_string()),
                label: Some("Phone".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("bridge token should be created")
        .0;
        let _ = create_sample(State(state.clone()), session_writer(&user), VerifiedJson(manual_sample(1200.0)))
            .await
            .expect("sample should be stored");
        sqlx::query("UPDATE users SET health_data_purged_at = NULL WHERE id = $1")
            .bind(user.id)
            .execute(&state.pool)
            .await
            .unwrap();

        let before = Utc::now();
        let status = crate::health_consent::set_consent(&state, user.id, false).await.unwrap();
        let purge_after = status.purge_after.expect("removal is scheduled");
        let grace = purge_after - before;
        assert!(grace >= Duration::hours(48) && grace < Duration::hours(48) + Duration::minutes(1), "{grace:?}");
        let mut parts = request_parts_with_token(&token.token);
        assert_unauthorized(
            HealthSampleWriter::from_request_parts(&mut parts, &state).await,
            "phone sync tokens are revoked on withdrawal",
        );

        // Withdrawing again doesn't postpone the removal.
        let again = crate::health_consent::set_consent(&state, user.id, false).await.unwrap();
        assert_eq!(again.purge_after, Some(purge_after));

        // Inside the grace period nothing is removed.
        crate::health_consent::purge_due(&state).await.unwrap();
        assert_eq!(sample_count(&state, user.id).await, 1);

        // After it, the data is gone and the removal is recorded.
        sqlx::query("UPDATE users SET health_data_purge_after = now() - interval '1 minute' WHERE id = $1")
            .bind(user.id)
            .execute(&state.pool)
            .await
            .unwrap();
        crate::health_consent::purge_due(&state).await.unwrap();
        assert_eq!(sample_count(&state, user.id).await, 0);
        let tokens: i64 = sqlx::query_scalar("SELECT count(*) FROM health_bridge_tokens WHERE user_id = $1")
            .bind(user.id)
            .fetch_one(&state.pool)
            .await
            .unwrap();
        assert_eq!(tokens, 0);
        let status = crate::health_consent::consent_status(&state, user.id).await.unwrap();
        assert!(!status.consent);
        assert!(status.purge_after.is_none());
        assert!(status.purged_at.is_some());

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn consenting_again_inside_the_grace_period_keeps_the_data() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let _ = create_sample(State(state.clone()), session_writer(&user), VerifiedJson(manual_sample(800.0)))
            .await
            .expect("sample should be stored");
        crate::health_consent::set_consent(&state, user.id, false).await.unwrap();
        crate::health_consent::set_consent(&state, user.id, true).await.unwrap();
        sqlx::query("UPDATE users SET health_data_purge_after = now() - interval '1 minute' WHERE id = $1 AND health_data_purge_after IS NOT NULL")
            .bind(user.id)
            .execute(&state.pool)
            .await
            .unwrap();
        crate::health_consent::purge_due(&state).await.unwrap();
        assert_eq!(sample_count(&state, user.id).await, 1);

        delete_test_user(&state, user.id).await;
    }

    #[tokio::test]
    async fn bridge_token_is_not_a_general_session_token() {
        let Some(state) = integration_state().await else {
            return;
        };
        let user = insert_test_user(&state).await;
        let auth = AuthenticatedUser {
            user: user.clone().into(),
        };
        let response = create_bridge_token(
            State(state.clone()),
            auth,
            Json(CreateHealthBridgeTokenRequest {
                provider_id: Some("samsung_health".to_string()),
                label: Some("Limited token".to_string()),
                expires_in_days: Some(30),
            }),
        )
        .await
        .expect("bridge token should be created")
        .0;

        let mut parts = request_parts_with_token(&response.token);
        assert_unauthorized(
            AuthenticatedUser::from_request_parts(&mut parts, &state).await,
            "bridge token should not authenticate as a normal session",
        );

        delete_test_user(&state, user.id).await;
    }

    async fn insert_test_user(state: &AppState) -> UserRecord {
        let user = test_support::insert_test_user(state, "bridge-test").await;
        sqlx::query("UPDATE users SET health_data_consent = true WHERE id = $1")
            .bind(user.id)
            .execute(&state.pool)
            .await
            .expect("consent should be stored");
        find_user_by_id(state, user.id).await.expect("test user should load")
    }

    fn trend_sample(
        kind: &str,
        value: f64,
        unit: &str,
        date: NaiveDate,
        hour: u32,
    ) -> HealthSampleDto {
        let recorded_at = date
            .and_hms_opt(hour, 0, 0)
            .expect("valid sample time")
            .and_utc();
        HealthSampleDto {
            id: Uuid::new_v4(),
            provider_id: "manual".to_string(),
            kind: kind.to_string(),
            value,
            unit: unit.to_string(),
            recorded_at,
            metadata: BTreeMap::new(),
            created_at: recorded_at,
        }
    }

    async fn bridge_writer_from_token(state: &AppState, token: &str) -> HealthSampleWriter {
        let mut parts = request_parts_with_token(token);
        HealthSampleWriter::from_request_parts(&mut parts, state)
            .await
            .expect("bridge token should authenticate as health sample writer")
    }

    fn assert_unauthorized<T>(result: Result<T, AppError>, message: &str) {
        match result {
            Ok(_) => panic!("{message}"),
            Err(error) => assert_eq!(error.status, StatusCode::UNAUTHORIZED),
        }
    }

    fn request_parts_with_token(token: &str) -> Parts {
        let (parts, _) = Request::builder()
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(())
            .expect("request should build")
            .into_parts();
        parts
    }
}
