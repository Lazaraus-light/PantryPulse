use serde_json::Value;
use sqlx::{Executor, Postgres};
use uuid::Uuid;

use crate::error::AppError;

pub async fn write_audit_log<'e, E>(
    executor: E,
    actor_user_id: Option<Uuid>,
    action: &str,
    metadata: Value,
) -> Result<(), AppError>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query(
        r#"
        INSERT INTO audit_logs (actor_user_id, action, metadata)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(actor_user_id)
    .bind(action)
    .bind(metadata)
    .execute(executor)
    .await?;

    Ok(())
}
