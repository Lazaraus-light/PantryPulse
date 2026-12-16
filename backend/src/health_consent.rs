//! Consent to processing health data, and removal of that data after consent
//! is withdrawn.
//!
//! Health data here means health samples (manual entries, phone sync, provider
//! sync), health provider connections, phone-sync (bridge) tokens, and the body
//! measurements in the encrypted profile (weight, height, body fat, birth year,
//! sex for BMR). Without consent none of it can be registered or viewed.
//!
//! Withdrawing consent stops processing immediately (endpoints refuse, bridge
//! tokens are revoked) and schedules permanent removal 48 hours later. Giving
//! consent again inside that window cancels the removal. The purge runs as a
//! background task and can also be run once with
//! `pantrypulse-backend purge-health-data`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::time::{interval, Duration as TokioDuration};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    audit::write_audit_log, auth::UserPrivateData, crypto::KeyScope, error::AppError, state::AppState,
};

/// Hours between withdrawing consent and the health data being removed.
pub const PURGE_GRACE_HOURS: i64 = 48;
const PURGE_INTERVAL_SECONDS: u64 = 15 * 60;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct HealthConsentStatus {
    /// Whether the user currently consents to health data processing.
    pub consent: bool,
    pub updated_at: Option<DateTime<Utc>>,
    /// Set after withdrawal: when the registered health data will be removed.
    pub purge_after: Option<DateTime<Utc>>,
    /// When health data was last removed after a withdrawal.
    pub purged_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateHealthConsentRequest {
    pub consent: bool,
}

pub async fn consent_status(state: &AppState, user_id: Uuid) -> Result<HealthConsentStatus, AppError> {
    sqlx::query_as::<_, HealthConsentStatus>(
        r#"
        SELECT health_data_consent AS consent,
               health_data_consent_updated_at AS updated_at,
               health_data_purge_after AS purge_after,
               health_data_purged_at AS purged_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("user not found"))
}

pub async fn has_consent(state: &AppState, user_id: Uuid) -> Result<bool, AppError> {
    Ok(consent_status(state, user_id).await?.consent)
}

/// Rejects the request unless the user has consented to health data processing.
pub async fn require_health_consent(state: &AppState, user_id: Uuid) -> Result<(), AppError> {
    if has_consent(state, user_id).await? {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "health data consent is required; give consent under Health or Settings > Data",
        ))
    }
}

pub async fn set_consent(
    state: &AppState,
    user_id: Uuid,
    consent: bool,
) -> Result<HealthConsentStatus, AppError> {
    let mut tx = state.pool.begin().await?;
    if consent {
        sqlx::query(
            r#"
            UPDATE users
            SET health_data_consent = true,
                health_data_consent_updated_at = now(),
                health_data_purge_after = NULL
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        write_audit_log(&mut *tx, Some(user_id), "health.consent.given", json!({ "user_id": user_id }))
            .await?;
    } else {
        // Keep an already scheduled removal time; withdrawing twice must not
        // postpone it.
        sqlx::query(
            r#"
            UPDATE users
            SET health_data_consent = false,
                health_data_consent_updated_at = now(),
                health_data_purge_after = COALESCE(
                    health_data_purge_after,
                    now() + ($2::bigint * interval '1 hour')
                )
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .bind(PURGE_GRACE_HOURS)
        .execute(&mut *tx)
        .await?;
        let revoked = sqlx::query(
            "UPDATE health_bridge_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        write_audit_log(
            &mut *tx,
            Some(user_id),
            "health.consent.withdrawn",
            json!({ "user_id": user_id, "revoked_bridge_tokens": revoked }),
        )
        .await?;
    }
    tx.commit().await?;
    consent_status(state, user_id).await
}

/// Removes health data for every user whose grace period has ended. Returns the
/// number of users whose data was removed.
pub async fn purge_due(state: &AppState) -> Result<u64, AppError> {
    let due: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM users
        WHERE health_data_consent = false
          AND health_data_purge_after IS NOT NULL
          AND health_data_purge_after <= now()
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let mut purged = 0;
    for user_id in due {
        if purge_user(state, user_id).await? {
            purged += 1;
        }
    }
    Ok(purged)
}

async fn purge_user(state: &AppState, user_id: Uuid) -> Result<bool, AppError> {
    let mut tx = state.pool.begin().await?;
    // Re-check under a row lock: the user may have consented again meanwhile.
    let profile: Option<Vec<u8>> = sqlx::query_scalar(
        r#"
        SELECT profile_ciphertext FROM users
        WHERE id = $1
          AND health_data_consent = false
          AND health_data_purge_after IS NOT NULL
          AND health_data_purge_after <= now()
        FOR UPDATE
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(profile) = profile else {
        return Ok(false);
    };

    let samples = sqlx::query("DELETE FROM health_samples WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let connections = sqlx::query("DELETE FROM health_connections WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let tokens = sqlx::query("DELETE FROM health_bridge_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();

    let mut private: UserPrivateData = state.crypto.decrypt_json("users.profile.v1", &profile)?;
    private.weight_kg = None;
    private.height_cm = None;
    private.body_fat_percent = None;
    private.birth_year = None;
    private.sex_for_bmr = None;
    let profile = state.crypto.encrypt_json(KeyScope::User(user_id), "users.profile.v1", &private)?;

    sqlx::query(
        r#"
        UPDATE users
        SET profile_ciphertext = $2,
            health_data_purge_after = NULL,
            health_data_purged_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(profile)
    .execute(&mut *tx)
    .await?;
    write_audit_log(
        &mut *tx,
        Some(user_id),
        "health.data.purged",
        json!({
            "user_id": user_id,
            "health_samples": samples,
            "health_connections": connections,
            "health_bridge_tokens": tokens,
            "body_measurements_cleared": true
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub fn spawn_health_data_purge(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = interval(TokioDuration::from_secs(PURGE_INTERVAL_SECONDS));
        loop {
            ticker.tick().await;
            match purge_due(&state).await {
                Ok(0) => {}
                Ok(count) => tracing::info!(count, "removed health data after consent withdrawal"),
                Err(error) => tracing::warn!(?error, "failed to remove health data after consent withdrawal"),
            }
        }
    });
}
