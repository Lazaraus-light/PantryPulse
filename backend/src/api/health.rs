use std::collections::{BTreeMap, HashMap};

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    health::providers::{
        provider_by_id, provider_descriptors, HealthProviderError, HealthSample,
        HealthSampleKind,
    },
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
        .route("/providers", get(list_providers))
        .route("/daily", get(daily_summary))
        .route("/samples", post(create_sample))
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

#[derive(Deserialize, ToSchema)]
pub struct CreateHealthSampleRequest {
    pub provider_id: Option<String>,
    pub source_sample_id: Option<String>,
    pub kind: String,
    pub value: f64,
    pub unit: String,
    pub recorded_at: Option<DateTime<Utc>>,
    pub metadata: Option<BTreeMap<String, String>>,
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
    post,
    path = "/api/health/samples",
    tag = "health",
    request_body = CreateHealthSampleRequest,
    responses((status = 200, body = HealthSampleDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_sample(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateHealthSampleRequest>,
) -> Result<Json<HealthSampleDto>, AppError> {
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
    let provider_id = payload.provider_id.unwrap_or_else(|| "manual".to_string());

    let sample = insert_health_sample(
        &state,
        auth.user.id,
        &provider_id,
        payload.source_sample_id.as_deref(),
        &private,
    )
    .await?
    .ok_or_else(|| AppError::conflict("health sample already exists"))?;

    if let Some(provider) = provider_by_id(&state.config, &provider_id) {
        let descriptor = provider.descriptor();
        if descriptor.enabled && descriptor.id != "mock" {
            upsert_connection(&state, auth.user.id, &descriptor, "connected").await?;
        }
    }

    Ok(Json(sample))
}

#[utoipa::path(
    post,
    path = "/api/health/sync",
    tag = "health",
    request_body = SyncHealthProviderRequest,
    responses((status = 200, body = SyncHealthProviderResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn sync_provider(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<SyncHealthProviderRequest>,
) -> Result<Json<SyncHealthProviderResponse>, AppError> {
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
) -> Result<Option<HealthSampleDto>, AppError> {
    let sample_ciphertext = state.crypto.encrypt_json("health.samples.v1", private)?;
    let source_sample_id_blind_index = source_sample_id
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            state.crypto.blind_index(
                "health.source_sample_id.v1",
                &format!("{provider_id}:{}", value.trim()),
            )
        })
        .transpose()?;

    let row = sqlx::query_as::<_, EncryptedHealthSampleRecord>(
        r#"
        INSERT INTO health_samples (
            id, user_id, provider_id, recorded_date, source_sample_id_blind_index, sample_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT DO NOTHING
        RETURNING id, provider_id, sample_ciphertext, created_at
        "#,
    )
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
        .encrypt_json("health.connections.v1", &private)?;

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
