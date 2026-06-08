use axum::http::HeaderMap;
use sqlx::Row;
use tokio::time::{interval, Duration};

use crate::{error::AppError, state::AppState};

const RATE_LIMIT_RETENTION_MULTIPLIER: i64 = 12;

pub async fn enforce_rate_limit(
    state: &AppState,
    scope: &str,
    identifier: &str,
    max_attempts: i64,
) -> Result<(), AppError> {
    if max_attempts <= 0 {
        return Ok(());
    }

    let window_seconds = state.config.auth_rate_limit_window_seconds.max(1);
    let bucket_key = state
        .crypto
        .blind_index("auth.rate_limit.v1", &format!("{scope}:{identifier}"))?;

    let row = sqlx::query(
        r#"
        INSERT INTO auth_rate_limits (bucket_key, attempts, window_started_at, updated_at)
        VALUES ($1, 1, now(), now())
        ON CONFLICT (bucket_key) DO UPDATE SET
          attempts = CASE
            WHEN auth_rate_limits.window_started_at <= now() - ($2::bigint * interval '1 second')
              THEN 1
            ELSE auth_rate_limits.attempts + 1
          END,
          window_started_at = CASE
            WHEN auth_rate_limits.window_started_at <= now() - ($2::bigint * interval '1 second')
              THEN now()
            ELSE auth_rate_limits.window_started_at
          END,
          updated_at = now()
        RETURNING attempts
        "#,
    )
    .bind(bucket_key)
    .bind(window_seconds)
    .fetch_one(&state.pool)
    .await?;
    let attempts: i32 = row.try_get("attempts")?;

    if i64::from(attempts) > max_attempts {
        return Err(AppError::too_many_requests(
            "too many attempts; try again later",
        ));
    }

    Ok(())
}

pub fn spawn_rate_limit_cleanup(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(300));
        loop {
            ticker.tick().await;
            if let Err(error) = cleanup_expired_rate_limits(&state).await {
                tracing::warn!(?error, "failed to clean expired rate limits");
            }
        }
    });
}

async fn cleanup_expired_rate_limits(state: &AppState) -> Result<(), AppError> {
    let window_seconds = state.config.auth_rate_limit_window_seconds.max(1);
    let retention_seconds = (window_seconds * RATE_LIMIT_RETENTION_MULTIPLIER).max(3600);

    sqlx::query(
        r#"
        DELETE FROM auth_rate_limits
        WHERE updated_at < now() - ($1::bigint * interval '1 second')
        "#,
    )
    .bind(retention_seconds)
    .execute(&state.pool)
    .await?;

    Ok(())
}

pub fn client_rate_limit_identifier(headers: &HeaderMap) -> String {
    first_header_value(headers, "x-forwarded-for")
        .and_then(|value| value.split(',').next().map(normalize_rate_limit_identifier))
        .or_else(|| {
            first_header_value(headers, "x-real-ip")
                .map(|value| normalize_rate_limit_identifier(&value))
        })
        .or_else(|| {
            first_header_value(headers, "forwarded")
                .map(|value| normalize_rate_limit_identifier(&value))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn first_header_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn normalize_rate_limit_identifier(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || ".:-_=[]".contains(*character))
        .take(128)
        .collect()
}
