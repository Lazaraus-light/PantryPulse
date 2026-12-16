//! Account deletion by deleting the key (cryptographic erasure).
//!
//! 1. `erase_user` deletes the user's data key and marks the user as erased in
//!    one transaction. What stays in the database can't be decrypted.
//! 2. After 48 hours, `scrub_audit_log` removes the user from the audit log.
//! 3. Every 30 days, `purge_erased_users` deletes the remaining rows.
//!
//! Restoring a database backup would bring back both the account and its key.
//! The erasure record prevents that. It is a file outside the database that
//! lists erased users as one-way hashes, and `enforce` erases them again before
//! the server accepts requests.

use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, PgConnection};
use tokio::time::{interval, Duration};
use uuid::Uuid;

use crate::{
    audit::write_audit_log, auth::UserPrivateData, crypto::KeyScope, error::AppError, state::AppState,
};

const PURGE_JOB: &str = "purge-erased-users";
const COMPACT_JOB: &str = "compact-data-keys";
const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
const RECORD_FILE: &str = "erased-users";
const RECORD_HEADER: &str = "\
# PantryPulse: accounts deleted on this server, as one-way hashes.
# Keep this file. It stops a restored backup from bringing the accounts back.
";

/// Erases a user. Returns false if there is no such user or it is erased already.
pub async fn erase_user(state: &AppState, user_id: Uuid) -> Result<bool, AppError> {
    let mut tx = state.pool.begin().await?;
    let user: Option<(Vec<u8>, String)> = sqlx::query_as(
        "SELECT profile_ciphertext, email_blind_index FROM users WHERE id = $1 AND erased_at IS NULL FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((profile, email_index)) = user else {
        return Ok(false);
    };
    let mut email_indexes = vec![email_index];
    // Audit entries from older versions have older lookup values. An unreadable
    // profile must not prevent the deletion.
    if let Ok(profile) = state.crypto.decrypt_json::<UserPrivateData>("users.profile.v1", &profile) {
        email_indexes.extend(state.crypto.legacy_blind_indexes("users.email.v1", &profile.email)?);
    }

    let households: Vec<Uuid> =
        sqlx::query_scalar("DELETE FROM household_members WHERE user_id = $1 RETURNING household_id")
            .bind(user_id)
            .fetch_all(&mut *tx)
            .await?;
    hand_over_shared_items(&mut tx, user_id).await?;

    // Other keys than the user's protect these, or they give access.
    for statement in [
        "DELETE FROM household_challenge_checkins WHERE user_id = $1",
        "DELETE FROM foods WHERE owner_user_id = $1 AND visibility = 'local'",
        "DELETE FROM health_bridge_tokens WHERE user_id = $1",
        "DELETE FROM password_reset_tokens WHERE user_id = $1",
    ] {
        sqlx::query(statement).bind(user_id).execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM account_invitations WHERE accepted_by = $1 OR invited_email_blind_index = ANY($2)")
        .bind(user_id)
        .bind(&email_indexes)
        .execute(&mut *tx)
        .await?;
    let removed_households = remove_empty_households(&mut tx, &households).await?;

    sqlx::query("DELETE FROM data_keys WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        r#"
        UPDATE users
        SET erased_at = now(),
            erased_email_indexes = $2,
            audit_scrubbed_at = NULL,
            email_blind_index = NULL,
            password_hash = NULL,
            is_active = false,
            sessions_valid_after = now(),
            health_data_purge_after = NULL,
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .bind(&email_indexes)
    .execute(&mut *tx)
    .await?;
    write_audit_log(&mut *tx, None, "account.deleted", json!({ "user_id": user_id })).await?;
    tx.commit().await?;

    state.crypto.forget(KeyScope::User(user_id));
    for household_id in removed_households {
        state.crypto.forget(KeyScope::Household(household_id));
    }
    // If this fails, the hourly check adds it from the marked row.
    if let Err(error) = add_to_record(&record_dir(state), &[user_id]) {
        tracing::error!(%error, "could not add a deleted account to the erasure record; trying again within an hour");
    }
    Ok(true)
}

/// Items shared with a household belong to the user who shared them. They go to
/// another member, so they stay when the user's row is deleted.
async fn hand_over_shared_items(connection: &mut PgConnection, user_id: Uuid) -> Result<(), AppError> {
    for table in ["pantry_items", "recipes", "shopping_lists"] {
        sqlx::query(AssertSqlSafe(format!(
            r#"
            UPDATE {table} item
            SET user_id = (
              SELECT member.user_id FROM household_members member
              WHERE member.household_id = item.household_id
              ORDER BY member.role = 'owner' DESC, member.joined_at, member.user_id
              LIMIT 1
            )
            WHERE item.user_id = $1
              AND item.visibility = 'household'
              AND EXISTS (SELECT 1 FROM household_members member WHERE member.household_id = item.household_id)
            "#
        )))
        .bind(user_id)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Returns the removed households. Their keys are deleted with them.
async fn remove_empty_households(
    connection: &mut PgConnection,
    households: &[Uuid],
) -> Result<Vec<Uuid>, AppError> {
    // Foods would otherwise stay behind without a household, and without the
    // household's key nobody could read them.
    sqlx::query(
        r#"
        DELETE FROM foods f
        WHERE f.household_id = ANY($1)
          AND f.visibility = 'household'
          AND NOT EXISTS (SELECT 1 FROM household_members hm WHERE hm.household_id = f.household_id)
        "#,
    )
    .bind(households)
    .execute(&mut *connection)
    .await?;
    Ok(sqlx::query_scalar(
        r#"
        DELETE FROM households h
        WHERE h.id = ANY($1)
          AND NOT EXISTS (SELECT 1 FROM household_members hm WHERE hm.household_id = h.id)
        RETURNING h.id
        "#,
    )
    .bind(households)
    .fetch_all(connection)
    .await?)
}

/// Applies the erasure record to the database and adds erased users that are
/// missing from it. Returns how many accounts were erased again.
pub async fn enforce(state: &AppState) -> Result<u64, AppError> {
    // Keys restored from a backup for users who are marked as erased.
    let restored_keys: Vec<Uuid> = sqlx::query_scalar(
        "DELETE FROM data_keys k USING users u WHERE u.id = k.user_id AND u.erased_at IS NOT NULL RETURNING u.id",
    )
    .fetch_all(&state.pool)
    .await?;
    for user_id in restored_keys {
        state.crypto.forget(KeyScope::User(user_id));
    }

    let dir = record_dir(state);
    let record = read_record(&dir).map_err(|error| {
        AppError::internal(format!(
            "can't read the erasure record {}: {error}. It lists deleted accounts that a restored backup \
             must not bring back. Make it readable for the backend.",
            dir.join(RECORD_FILE).display()
        ))
    })?;
    let users: Vec<(Uuid, bool)> = sqlx::query_as("SELECT id, erased_at IS NOT NULL FROM users")
        .fetch_all(&state.pool)
        .await?;
    let mut erased_again = 0;
    let mut missing = Vec::new();
    for (user_id, erased) in users {
        match (erased, record.contains(&record_entry(user_id))) {
            (false, true) => erased_again += u64::from(erase_user(state, user_id).await?),
            (true, false) => missing.push(user_id),
            _ => {}
        }
    }
    if erased_again > 0 {
        tracing::warn!(count = erased_again, "erased accounts again that a restored backup had brought back");
    }
    if let Err(error) = add_to_record(&dir, &missing) {
        tracing::error!(%error, "could not update the erasure record; a restored backup could bring deleted accounts back");
    }
    Ok(erased_again)
}

/// Tells the operator when the volume for the erasure record is missing.
pub fn warn_if_not_recorded(state: &AppState) {
    let dir = record_dir(state);
    if !dir.is_dir() {
        tracing::warn!(
            path = %dir.display(),
            "there is no directory for the erasure record, so restoring an old backup can bring deleted accounts \
             back; use the docker-compose.yml or k3s manifest of this version to add it"
        );
    }
}

fn record_dir(state: &AppState) -> PathBuf {
    PathBuf::from(&state.config.erasure_record_dir)
}

/// User ids are random, so a hash identifies a user only to someone who already
/// has the id, for example in an old backup.
fn record_entry(user_id: Uuid) -> String {
    let mut hash = Sha256::new();
    hash.update(b"pantrypulse-erased-user-v1");
    hash.update(user_id.as_bytes());
    hex::encode(hash.finalize())
}

fn read_record(dir: &Path) -> io::Result<HashSet<String>> {
    match fs::read_to_string(dir.join(RECORD_FILE)) {
        Ok(record) => Ok(record.lines().map(|line| line.trim().to_string()).collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(HashSet::new()),
        Err(error) => Err(error),
    }
}

fn add_to_record(dir: &Path, users: &[Uuid]) -> io::Result<()> {
    if users.is_empty() || !dir.is_dir() {
        return Ok(());
    }
    let mut file = OpenOptions::new().create(true).append(true).open(dir.join(RECORD_FILE))?;
    let mut lines = String::new();
    if file.metadata()?.len() == 0 {
        lines.push_str(RECORD_HEADER);
    }
    for user_id in users {
        lines.push_str(&record_entry(*user_id));
        lines.push('\n');
    }
    file.write_all(lines.as_bytes())?;
    file.sync_all()
}

/// Deleted rows stay in the table file until it is rewritten. Skipped while a
/// backup reads the table, and tried again an hour later.
pub async fn compact_keys(state: &AppState) -> Result<bool, AppError> {
    let mut connection = state.pool.acquire().await?;
    let pending: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1 FROM users
          WHERE erased_at > COALESCE((SELECT last_run_at FROM maintenance_jobs WHERE name = $1), '-infinity')
        )
        "#,
    )
    .bind(COMPACT_JOB)
    .fetch_one(&mut *connection)
    .await?;
    if !pending {
        return Ok(false);
    }
    let started: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT now()").fetch_one(&mut *connection).await?;
    sqlx::raw_sql("SET lock_timeout = '5s'").execute(&mut *connection).await?;
    let compacted = sqlx::raw_sql("VACUUM (FULL) data_keys").execute(&mut *connection).await;
    sqlx::raw_sql("RESET lock_timeout").execute(&mut *connection).await?;
    compacted?;
    set_last_run(&mut connection, COMPACT_JOB, started).await?;
    Ok(true)
}

async fn set_last_run(
    connection: &mut PgConnection,
    job: &str,
    time: chrono::DateTime<chrono::Utc>,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO maintenance_jobs (name, last_run_at) VALUES ($1, $2)
        ON CONFLICT (name) DO UPDATE SET last_run_at = EXCLUDED.last_run_at
        "#,
    )
    .bind(job)
    .bind(time)
    .execute(connection)
    .await?;
    Ok(())
}

/// Removes users erased more than 48 hours ago from the audit log. The entries
/// stay, without the user's id and email lookup value.
pub async fn scrub_audit_log(state: &AppState) -> Result<u64, AppError> {
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE audit_scrubbed_at IS NULL AND erased_at <= now() - interval '48 hours'",
    )
    .fetch_all(&state.pool)
    .await?;
    let count = due.len() as u64;
    for user_id in due {
        let mut tx = state.pool.begin().await?;
        // An email address can be registered again. Entries after the deletion
        // then belong to the new account.
        sqlx::query(
            r#"
            WITH erased AS (
              SELECT id::text AS id, erased_at, COALESCE(erased_email_indexes, '{}') AS indexes,
                     EXISTS (SELECT 1 FROM users u WHERE u.email_blind_index = ANY(erased.erased_email_indexes)) AS reused
              FROM users erased
              WHERE id = $1
            )
            UPDATE audit_logs log
            SET actor_user_id = NULLIF(log.actor_user_id, $1),
                metadata = COALESCE((
                  SELECT jsonb_object_agg(entry.key, entry.value)
                  FROM jsonb_each(log.metadata) entry
                  WHERE entry.value #>> '{}' IS DISTINCT FROM erased.id
                    AND NOT (
                      COALESCE(entry.value #>> '{}' = ANY(erased.indexes), false)
                      AND (NOT erased.reused OR log.created_at <= erased.erased_at)
                    )
                ), '{}')
            FROM erased
            WHERE log.actor_user_id = $1
               OR strpos(log.metadata::text, erased.id) > 0
               OR log.metadata ->> 'email_blind_index' = ANY(erased.indexes)
            "#,
        )
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE users SET audit_scrubbed_at = now(), erased_email_indexes = NULL WHERE id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok(count)
}

#[derive(Debug, PartialEq, Eq)]
pub enum PurgeOutcome {
    /// The last run was less than 30 days ago.
    NotDue,
    /// Data from an older version hasn't been moved to per-user keys yet.
    Upgrading,
    Done { removed: u64, unexplained: Vec<Uuid> },
}

/// Deletes erased users with everything that still belongs to them. Users
/// erased less than 48 hours ago wait for the next run, because the audit log
/// still refers to them.
pub async fn purge_erased_users(state: &AppState, only_if_due: bool) -> Result<PurgeOutcome, AppError> {
    let mut tx = state.pool.begin().await?;
    // Without a stored time, the schedule starts now.
    sqlx::query("INSERT INTO maintenance_jobs (name, last_run_at) VALUES ($1, now()) ON CONFLICT (name) DO NOTHING")
        .bind(PURGE_JOB)
        .execute(&mut *tx)
        .await?;
    let due: bool = sqlx::query_scalar(
        "SELECT last_run_at <= now() - interval '30 days' FROM maintenance_jobs WHERE name = $1 FOR UPDATE",
    )
    .bind(PURGE_JOB)
    .fetch_one(&mut *tx)
    .await?;
    if only_if_due && !due {
        tx.commit().await?;
        return Ok(PurgeOutcome::NotDue);
    }
    let upgrading: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
          SELECT 1 FROM users
          WHERE erased_at IS NULL
            AND substring(profile_ciphertext FROM 1 FOR 6) = 'PPENC1'::bytea
            AND NOT EXISTS (SELECT 1 FROM data_keys WHERE user_id = users.id)
        )
        "#,
    )
    .fetch_one(&mut *tx)
    .await?;
    if upgrading {
        return Ok(PurgeOutcome::Upgrading);
    }

    let removed = sqlx::query(
        r#"
        DELETE FROM users
        WHERE erased_at IS NOT NULL
          AND audit_scrubbed_at IS NOT NULL
          AND NOT EXISTS (SELECT 1 FROM data_keys WHERE user_id = users.id)
        "#,
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    // A missing key without the marker is damage, not a deletion.
    let unexplained: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM users
        WHERE erased_at IS NULL
          AND NOT EXISTS (SELECT 1 FROM data_keys WHERE user_id = users.id)
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    write_audit_log(
        &mut *tx,
        None,
        "accounts.erased_users_purged",
        json!({ "removed": removed, "users_without_key_kept": unexplained.len() }),
    )
    .await?;
    sqlx::query("UPDATE maintenance_jobs SET last_run_at = now() WHERE name = $1")
        .bind(PURGE_JOB)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(PurgeOutcome::Done { removed, unexplained })
}

/// Hourly, so that a server that isn't always on still gets there.
pub fn spawn_erasure_jobs(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = interval(CHECK_INTERVAL);
        loop {
            ticker.tick().await;
            if let Err(error) = enforce(&state).await {
                tracing::error!(error = error.message, "failed to apply the erasure record");
            }
            if let Err(error) = compact_keys(&state).await {
                tracing::warn!(error = error.message, "failed to compact the key table; trying again in an hour");
            }
            if let Err(error) = scrub_audit_log(&state).await {
                tracing::warn!(error = error.message, "failed to remove deleted users from the audit log");
            }
            match purge_erased_users(&state, true).await {
                Ok(PurgeOutcome::NotDue) => {}
                Ok(PurgeOutcome::Upgrading) => tracing::warn!("not removing erased users: some users have no key yet"),
                Ok(PurgeOutcome::Done { removed, unexplained }) => {
                    tracing::info!(removed, "removed the remaining rows of erased users");
                    if !unexplained.is_empty() {
                        tracing::error!(
                            users = ?unexplained,
                            "users without a data key were not deleted by their owners; nothing was removed. \
                             Restore their keys from a backup"
                        );
                    }
                }
                Err(error) => tracing::warn!(error = error.message, "failed to remove erased users"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use axum::{
        extract::{Path as UrlPath, Query, State},
        http::HeaderMap,
        Json,
    };
    use serde_json::Value;

    use super::*;
    use crate::{
        api::{account, admin, auth, pantry},
        auth::{authenticate_session, create_token, find_user_by_id, AuthenticatedUser, UserDto},
        config::DEFAULT_DEV_DATA_ENCRYPTION_KEY as KEY,
        data_keys::{create_key, prepare},
        test_support::{insert_test_user, TestDatabase},
    };

    struct Server {
        database: TestDatabase,
        state: AppState,
        record: PathBuf,
    }

    impl Server {
        async fn start() -> Option<Self> {
            let database = TestDatabase::create().await?;
            let record = std::env::temp_dir().join(format!("pantrypulse-record-{}", Uuid::new_v4()));
            fs::create_dir(&record).unwrap();
            let mut server = Self { state: database.state(KEY, None), database, record };
            server.restart().await;
            Some(server)
        }

        async fn restart(&mut self) {
            self.state = self.database.state(KEY, None);
            self.state.config.erasure_record_dir = self.record.display().to_string();
            prepare(&self.state.crypto, &self.state.pool).await.unwrap();
        }

        async fn delete_account(&self, user: &UserDto) {
            let status = account::delete_account(
                State(self.state.clone()),
                AuthenticatedUser { user: user.clone() },
                Json(serde_json::from_value(json!({ "password": "test-password-123", "confirmation": "DELETE" })).unwrap()),
            )
            .await
            .unwrap();
            assert_eq!(status, axum::http::StatusCode::NO_CONTENT);
        }

        async fn run(&self, sql: &'static str, id: Uuid) {
            sqlx::query(sql).bind(id).execute(&self.state.pool).await.unwrap();
        }

        async fn count(&self, sql: &'static str, id: Uuid) -> i64 {
            sqlx::query_scalar(sql).bind(id).fetch_one(&self.state.pool).await.unwrap()
        }

        async fn stop(self) {
            fs::remove_dir_all(&self.record).unwrap();
            self.database.remove().await;
        }
    }

    const USER_ROWS: &str = "SELECT count(*) FROM users WHERE id = $1";
    const USER_KEYS: &str = "SELECT count(*) FROM data_keys WHERE user_id = $1";
    const ERASED_LONG_AGO: &str = "UPDATE users SET erased_at = now() - interval '49 hours' WHERE id = $1";

    async fn login(state: &AppState, user: &UserDto) -> Result<(), AppError> {
        let request = json!({ "email": user.email, "password": "test-password-123" });
        auth::login(HeaderMap::new(), State(state.clone()), Json(serde_json::from_value(request).unwrap()))
            .await
            .map(|_| ())
    }

    /// Makes a household with both users, with a pantry item shared by the first.
    async fn share_household(state: &AppState, owner: &UserDto, member: &UserDto) -> (Uuid, Uuid) {
        let household = Uuid::new_v4();
        let mut tx = state.pool.begin().await.unwrap();
        create_key(&state.crypto, &mut tx, KeyScope::Household(household)).await.unwrap();
        sqlx::query("INSERT INTO households (id, name_ciphertext) VALUES ($1, $2)")
            .bind(household)
            .bind(state.crypto.encrypt_json(KeyScope::Household(household), "households.name.v1", &json!({ "name": "Home" })).unwrap())
            .execute(&mut *tx)
            .await
            .unwrap();
        for user in [owner, member] {
            sqlx::query("INSERT INTO household_members (household_id, user_id) VALUES ($1, $2)")
                .bind(household)
                .bind(user.id)
                .execute(&mut *tx)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();

        let item = pantry::create_pantry_item(
            State(state.clone()),
            AuthenticatedUser { user: owner.clone() },
            Json(serde_json::from_value(json!({ "name": "Rice", "visibility": "household", "household_id": household })).unwrap()),
        )
        .await
        .unwrap()
        .0;
        (household, item.id)
    }

    #[tokio::test]
    async fn deleting_an_account_leaves_only_unreadable_data() {
        let Some(server) = Server::start().await else { return };
        let state = &server.state;
        let (user, other) = (insert_test_user(state, "leaving").await, insert_test_user(state, "staying").await);
        let session = create_token(&user, state).unwrap();
        authenticate_session(state, &session).await.unwrap();
        login(state, &user).await.unwrap_or_else(|error| panic!("{}", error.message));

        let payload = state
            .crypto
            .encrypt_json(KeyScope::User(user.id), "meal_logs.entry.v1", &json!({ "food": "Soup" }))
            .unwrap();
        sqlx::query("INSERT INTO meal_logs (user_id, logged_date, entry_ciphertext) VALUES ($1, '2026-06-01', $2)")
            .bind(user.id)
            .bind(&payload)
            .execute(&state.pool)
            .await
            .unwrap();
        server.run("INSERT INTO health_bridge_tokens (user_id, provider_id, token_blind_index, token_ciphertext, expires_at) VALUES ($1, 'samsung_health', 'x', 'x', now() + interval '1 day')", user.id).await;
        server.run("INSERT INTO account_invitations (accepted_by, token_blind_index, invite_ciphertext, expires_at) VALUES ($1, 'x', 'x', now())", user.id).await;

        server.delete_account(&user).await;

        assert_eq!(server.count(USER_KEYS, user.id).await, 0);
        assert!(state.crypto.decrypt_json::<Value>("meal_logs.entry.v1", &payload).is_err());
        // Nor after a restart, with every key that is left.
        let fresh = server.database.state(KEY, None);
        prepare(&fresh.crypto, &fresh.pool).await.unwrap();
        for (context, sql) in [
            ("meal_logs.entry.v1", "SELECT entry_ciphertext FROM meal_logs WHERE user_id = $1"),
            ("users.profile.v1", "SELECT profile_ciphertext FROM users WHERE id = $1"),
        ] {
            let stored: Vec<u8> = sqlx::query_scalar(sql).bind(user.id).fetch_one(&state.pool).await.unwrap();
            assert!(fresh.crypto.decrypt_json::<Value>(context, &stored).is_err(), "{context}");
        }

        assert_eq!(authenticate_session(state, &session).await.unwrap_err().status, 401);
        assert_eq!(login(state, &user).await.unwrap_err().status, 401);
        assert_eq!(find_user_by_id(state, user.id).await.unwrap_err().status, 401);
        assert_eq!(server.count("SELECT count(*) FROM health_bridge_tokens WHERE user_id = $1", user.id).await, 0);
        assert_eq!(server.count("SELECT count(*) FROM account_invitations WHERE accepted_by = $1", user.id).await, 0);

        // The admin list still works, and the email address is free again.
        let admin = AuthenticatedUser { user: UserDto { is_admin: true, ..other.clone() } };
        let users = admin::list_users(State(state.clone()), admin, Query(serde_json::from_value(json!({})).unwrap()))
            .await
            .unwrap()
            .0
            .users;
        assert_eq!(users.iter().map(|user| user.id).collect::<Vec<_>>(), [other.id]);
        let index = state.crypto.blind_index("users.email.v1", &user.email).unwrap();
        sqlx::query("UPDATE users SET email_blind_index = $2 WHERE id = $1")
            .bind(other.id)
            .bind(index)
            .execute(&state.pool)
            .await
            .unwrap();
        server.stop().await;
    }

    #[tokio::test]
    async fn household_members_keep_shared_items() {
        let Some(server) = Server::start().await else { return };
        let state = &server.state;
        let (owner, member) = (insert_test_user(state, "owner").await, insert_test_user(state, "member").await);
        let (household, item) = share_household(state, &owner, &member).await;

        server.delete_account(&owner).await;
        server.run(ERASED_LONG_AGO, owner.id).await;
        scrub_audit_log(state).await.unwrap();
        purge_erased_users(state, false).await.unwrap();
        assert_eq!(server.count(USER_ROWS, owner.id).await, 0);

        let food = pantry::get_pantry_item(State(state.clone()), AuthenticatedUser { user: member.clone() }, UrlPath(item))
            .await
            .unwrap_or_else(|error| panic!("{}", error.message))
            .0;
        assert_eq!(food.name, "Rice");

        // The last member takes the household and its key along.
        server.delete_account(&member).await;
        assert_eq!(server.count("SELECT count(*) FROM data_keys WHERE household_id = $1", household).await, 0);
        assert_eq!(server.count("SELECT count(*) FROM pantry_items WHERE id = $1", item).await, 0);
        assert!(!state.crypto.has_key(KeyScope::Household(household)));
        server.stop().await;
    }

    #[tokio::test]
    async fn the_job_removes_only_users_marked_as_erased() {
        let Some(mut server) = Server::start().await else { return };
        let (erased, damaged, recent, active) = (
            insert_test_user(&server.state, "erased").await,
            insert_test_user(&server.state, "damaged").await,
            insert_test_user(&server.state, "recent").await,
            insert_test_user(&server.state, "active").await,
        );
        server.delete_account(&erased).await;
        server.delete_account(&recent).await;
        server.run(ERASED_LONG_AGO, erased.id).await;
        server.run("DELETE FROM data_keys WHERE user_id = $1", damaged.id).await;

        // Not due, also after a restart.
        server.restart().await;
        scrub_audit_log(&server.state).await.unwrap();
        assert_eq!(purge_erased_users(&server.state, true).await.unwrap(), PurgeOutcome::NotDue);
        assert_eq!(server.count(USER_ROWS, erased.id).await, 1);

        sqlx::query("UPDATE maintenance_jobs SET last_run_at = now() - interval '30 days' WHERE name = $1")
            .bind(PURGE_JOB)
            .execute(&server.state.pool)
            .await
            .unwrap();
        let outcome = purge_erased_users(&server.state, true).await.unwrap();
        assert_eq!(outcome, PurgeOutcome::Done { removed: 1, unexplained: vec![damaged.id] });
        for (user, rows) in [(&erased, 0), (&damaged, 1), (&recent, 1), (&active, 1)] {
            assert_eq!(server.count(USER_ROWS, user.id).await, rows, "{}", user.display_name);
        }
        assert_eq!(purge_erased_users(&server.state, true).await.unwrap(), PurgeOutcome::NotDue);

        let entry: Value =
            sqlx::query_scalar("SELECT metadata FROM audit_logs WHERE action = 'accounts.erased_users_purged'")
                .fetch_one(&server.state.pool)
                .await
                .unwrap();
        assert_eq!(entry, json!({ "removed": 1, "users_without_key_kept": 1 }));
        server.stop().await;
    }

    #[tokio::test]
    async fn a_restored_backup_does_not_bring_an_account_back() {
        let Some(mut server) = Server::start().await else { return };
        let (user, other) = (insert_test_user(&server.state, "deleted").await, insert_test_user(&server.state, "other").await);
        sqlx::raw_sql("CREATE TABLE backup_users AS SELECT * FROM users; CREATE TABLE backup_keys AS SELECT * FROM data_keys;")
            .execute(&server.state.pool)
            .await
            .unwrap();
        server.delete_account(&user).await;
        let record = fs::read_to_string(server.record.join(RECORD_FILE)).unwrap();
        assert!(record.contains(&record_entry(user.id)) && !record.contains(&user.id.to_string()));

        for restore in [
            // Everything from before the deletion.
            "DELETE FROM users WHERE id = $1",
            // Only the key table.
            "SELECT $1",
        ] {
            server.run(restore, user.id).await;
            sqlx::raw_sql(
                "BEGIN; INSERT INTO users SELECT * FROM backup_users ON CONFLICT DO NOTHING;
                 INSERT INTO data_keys SELECT * FROM backup_keys ON CONFLICT DO NOTHING; COMMIT;",
            )
            .execute(&server.state.pool)
            .await
            .unwrap();
            assert_eq!(server.count(USER_KEYS, user.id).await, 1);

            server.restart().await;
            enforce(&server.state).await.unwrap();
            assert_eq!(server.count(USER_KEYS, user.id).await, 0);
            assert_eq!(server.count("SELECT count(*) FROM users WHERE id = $1 AND erased_at IS NOT NULL", user.id).await, 1);
            assert!(!server.state.crypto.has_key(KeyScope::User(user.id)));
            assert!(login(&server.state, &user).await.is_err());
            assert!(login(&server.state, &other).await.is_ok());
        }

        // A record that went missing is filled in again from the marked rows.
        fs::remove_file(server.record.join(RECORD_FILE)).unwrap();
        enforce(&server.state).await.unwrap();
        assert!(read_record(&server.record).unwrap().contains(&record_entry(user.id)));

        // An unreadable record stops the start.
        fs::remove_file(server.record.join(RECORD_FILE)).unwrap();
        fs::create_dir(server.record.join(RECORD_FILE)).unwrap();
        assert!(enforce(&server.state).await.unwrap_err().message.contains("can't read the erasure record"));
        server.stop().await;
    }

    #[tokio::test]
    async fn the_audit_log_forgets_erased_users_after_48_hours() {
        let Some(server) = Server::start().await else { return };
        let state = &server.state;
        let (user, admin) = (insert_test_user(state, "gone").await, insert_test_user(state, "admin").await);
        login(state, &user).await.unwrap();
        let index = state.crypto.blind_index("users.email.v1", &user.email).unwrap();
        write_audit_log(&state.pool, None, "auth.login.failure", json!({ "email_blind_index": index, "reason": "not_found" }))
            .await
            .unwrap();
        write_audit_log(&state.pool, Some(admin.id), "admin.users.temporary_password", json!({ "user_id": user.id }))
            .await
            .unwrap();
        server.delete_account(&user).await;

        let mentions = || async {
            let entries: Vec<String> = sqlx::query_scalar("SELECT concat(actor_user_id, metadata) FROM audit_logs")
                .fetch_all(&state.pool)
                .await
                .unwrap();
            entries.iter().filter(|entry| entry.contains(&user.id.to_string()) || entry.contains(&index)).count()
        };
        assert_eq!(scrub_audit_log(state).await.unwrap(), 0);
        assert!(mentions().await >= 4);

        server.run(ERASED_LONG_AGO, user.id).await;
        assert_eq!(scrub_audit_log(state).await.unwrap(), 1);
        assert_eq!(mentions().await, 0);
        let (actor, metadata): (Option<Uuid>, Value) =
            sqlx::query_as("SELECT actor_user_id, metadata FROM audit_logs WHERE action = 'admin.users.temporary_password'")
                .fetch_one(&state.pool)
                .await
                .unwrap();
        assert_eq!((actor, metadata), (Some(admin.id), json!({})));
        let reason: String =
            sqlx::query_scalar("SELECT metadata ->> 'reason' FROM audit_logs WHERE action = 'auth.login.failure'")
                .fetch_one(&state.pool)
                .await
                .unwrap();
        assert_eq!(reason, "not_found");
        server.stop().await;
    }

    #[tokio::test]
    async fn compacting_removes_the_key_from_the_table_file() {
        let Some(server) = Server::start().await else { return };
        let state = &server.state;
        let user = insert_test_user(state, "compact").await;
        assert!(!compact_keys(state).await.unwrap(), "nothing was erased");
        assert!(erase_user(state, user.id).await.unwrap());
        assert!(!erase_user(state, user.id).await.unwrap(), "already erased");

        let file = || async {
            sqlx::query_scalar::<_, String>("SELECT pg_relation_filepath('data_keys')")
                .fetch_one(&state.pool)
                .await
                .unwrap()
        };
        let before = file().await;
        assert!(compact_keys(state).await.unwrap());
        assert_ne!(file().await, before, "the table should be in a new file");
        assert!(!compact_keys(state).await.unwrap());
        server.stop().await;
    }
}
