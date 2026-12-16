//! Stored data keys, and the automatic upgrade of data from older versions.
//!
//! `prepare` runs at startup, before the server accepts requests:
//!
//! 1. Load the keys, rewrapping those still wrapped with
//!    `DATA_ENCRYPTION_KEY_PREVIOUS`.
//! 2. Check that the configured root key fits the data. If it doesn't, stop
//!    before anything is written.
//! 3. Give existing users and households a key, re-encrypt `PPENC1` payloads
//!    and recompute lookup values.
//!
//! Step 3 commits in small batches and only touches rows still in the old
//! format, so an interrupted upgrade continues at the next start.

use std::collections::HashSet;

use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use tokio::time::{interval, Duration};
use uuid::Uuid;

use crate::{
    crypto::{opens_legacy_payload, Crypto, CryptoError, KeyScope, INDEX_PREFIX},
    state::AppState,
};

const UPGRADE_LOCK: i64 = 7_182_027;
const BATCH_SIZE: i64 = 200;
const SAMPLE_SIZE: i64 = 20;
const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error(
        "DATA_ENCRYPTION_KEY does not match this database: {0} stored key(s) were protected with a \
         different key. Nothing was changed. Restore the DATA_ENCRYPTION_KEY this server used before. \
         If you are replacing it on purpose, also set DATA_ENCRYPTION_KEY_PREVIOUS to the old one."
    )]
    WrongRootKey(usize),
    #[error(
        "DATA_ENCRYPTION_KEY does not match this database: it can't decrypt the existing data. \
         Nothing was changed. Restore the DATA_ENCRYPTION_KEY this server used before. If you are \
         replacing it on purpose, also set DATA_ENCRYPTION_KEY_PREVIOUS to the old one."
    )]
    WrongRootKeyForOldData,
    #[error(
        "the data_keys table is missing keys that the stored data needs. Nothing was changed. \
         Restore the database together with its keys, see Backups in DEPLOYMENT.md."
    )]
    MissingKeys,
    #[error("the stored {0} key is damaged. Restore the whole database from a backup.")]
    DamagedKey(&'static str),
}

/// A table with one encrypted column. `user` and `household` are SQL
/// expressions for the owner of the key; the household wins, and with neither
/// the instance key is used. They must match what the API uses when writing.
struct EncryptedTable {
    table: &'static str,
    column: &'static str,
    context: &'static str,
    user: &'static str,
    household: &'static str,
    join: &'static str,
}

const fn user_table(table: &'static str, column: &'static str, context: &'static str) -> EncryptedTable {
    EncryptedTable { table, column, context, user: "t.user_id", household: "NULL", join: "" }
}

const fn household_table(table: &'static str, column: &'static str, context: &'static str) -> EncryptedTable {
    EncryptedTable { table, column, context, user: "NULL", household: "t.household_id", join: "" }
}

const fn shared_table(table: &'static str, column: &'static str, context: &'static str) -> EncryptedTable {
    EncryptedTable {
        table,
        column,
        context,
        user: "t.user_id",
        household: "CASE WHEN t.visibility = 'household' THEN t.household_id END",
        join: "",
    }
}

const ENCRYPTED_TABLES: &[EncryptedTable] = &[
    EncryptedTable { user: "t.id", ..user_table("users", "profile_ciphertext", "users.profile.v1") },
    EncryptedTable { household: "t.id", ..household_table("households", "name_ciphertext", "households.name.v1") },
    user_table("meal_logs", "entry_ciphertext", "meal_logs.entry.v1"),
    user_table("goals", "goal_ciphertext", "goals.current.v1"),
    user_table("health_connections", "config_ciphertext", "health.connections.v1"),
    user_table("health_samples", "sample_ciphertext", "health.samples.v1"),
    user_table("health_bridge_tokens", "token_ciphertext", "health.bridge_tokens.v1"),
    user_table("food_entry_drafts", "draft_ciphertext", "food_entry_drafts.v1"),
    user_table("planned_meals", "plan_ciphertext", "planned_meals.plan.v1"),
    user_table("recipe_leftovers", "leftover_ciphertext", "recipe_leftovers.leftover.v1"),
    EncryptedTable {
        user: "CASE WHEN t.visibility = 'local' THEN t.owner_user_id END",
        ..shared_table("foods", "food_ciphertext", "foods.private.v1")
    },
    shared_table("pantry_items", "item_ciphertext", "pantry_items.item.v1"),
    shared_table("recipes", "recipe_ciphertext", "recipes.recipe.v1"),
    shared_table("shopping_lists", "list_ciphertext", "shopping_lists.list.v1"),
    EncryptedTable {
        table: "shopping_list_items",
        column: "item_ciphertext",
        context: "shopping_lists.item.v1",
        user: "list.user_id",
        household: "CASE WHEN list.visibility = 'household' THEN list.household_id END",
        join: "JOIN shopping_lists list ON list.id = t.shopping_list_id",
    },
    household_table("household_shared_meals", "meal_ciphertext", "household_shared_meals.v1"),
    household_table("household_recipes", "recipe_ciphertext", "household_recipes.v1"),
    household_table("household_challenges", "challenge_ciphertext", "household_challenges.v1"),
    EncryptedTable {
        table: "household_challenge_checkins",
        column: "value_ciphertext",
        context: "household_challenge_checkins.v1",
        user: "NULL",
        household: "challenge.household_id",
        join: "JOIN household_challenges challenge ON challenge.id = t.challenge_id",
    },
    EncryptedTable {
        user: "NULL",
        ..user_table("account_invitations", "invite_ciphertext", "auth.invitations.v1")
    },
];

/// A lookup value that can be recomputed from a field in the same row's
/// payload. The others can't: tokens, which are matched through
/// `Crypto::token_indexes`, and health sample source ids, which are updated
/// when the phone sends the sample again.
struct IndexedField {
    table: &'static str,
    index_column: &'static str,
    index_context: &'static str,
    payload_column: &'static str,
    payload_context: &'static str,
    field: &'static str,
}

const INDEXED_FIELDS: &[IndexedField] = &[
    IndexedField {
        table: "users",
        index_column: "email_blind_index",
        index_context: "users.email.v1",
        payload_column: "profile_ciphertext",
        payload_context: "users.profile.v1",
        field: "email",
    },
    IndexedField {
        table: "foods",
        index_column: "barcode_blind_index",
        index_context: "foods.barcode.v1",
        payload_column: "food_ciphertext",
        payload_context: "foods.private.v1",
        field: "barcode",
    },
    IndexedField {
        table: "account_invitations",
        index_column: "invited_email_blind_index",
        index_context: "users.email.v1",
        payload_column: "invite_ciphertext",
        payload_context: "auth.invitations.v1",
        field: "invited_email",
    },
];

/// Creates and stores the key for a new user or household. Call it in the
/// transaction that creates the owner.
pub async fn create_key(
    crypto: &Crypto,
    connection: &mut PgConnection,
    scope: KeyScope,
) -> Result<(), KeyError> {
    store_key(crypto, connection, scope, Crypto::generate_key()?).await
}

async fn store_key(
    crypto: &Crypto,
    connection: &mut PgConnection,
    scope: KeyScope,
    key: crate::key_wrap::KeyBytes,
) -> Result<(), KeyError> {
    let id = Uuid::new_v4();
    let wrapped = crypto.root().wrap(id, scope, &key)?;
    sqlx::query(
        r#"
        INSERT INTO data_keys (id, scope, user_id, household_id, root_id, wrapped_key)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(id)
    .bind(scope.name())
    .bind(scope.user_id())
    .bind(scope.household_id())
    .bind(crypto.root().id())
    .bind(wrapped)
    .execute(connection)
    .await?;
    crypto.add_key(id, scope, key);
    Ok(())
}

/// Loads all keys and upgrades data from older versions. Must succeed before
/// requests are served.
pub async fn prepare(crypto: &Crypto, pool: &PgPool) -> Result<(), KeyError> {
    let mut connection = pool.acquire().await?;
    // Only one process upgrades at a time; another waits, then finds it done.
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(UPGRADE_LOCK)
        .execute(&mut *connection)
        .await?;
    let result = prepare_locked(crypto, &mut connection).await;
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(UPGRADE_LOCK)
        .execute(&mut *connection)
        .await;
    result?;
    unlocked?;
    Ok(())
}

async fn prepare_locked(crypto: &Crypto, connection: &mut PgConnection) -> Result<(), KeyError> {
    load_keys(crypto, connection).await?;

    let old_data = find_legacy_roots(crypto, connection).await?;
    for scope in [KeyScope::Instance, KeyScope::Index] {
        if !crypto.has_key(scope) {
            refuse_if_keys_are_missing(connection).await?;
            create_key(crypto, connection, scope).await?;
        }
    }
    if old_data {
        tracing::info!("upgrading stored data to per-user encryption keys; the server starts when this is done");
        create_owner_keys(crypto, connection).await?;
        for table in ENCRYPTED_TABLES {
            reencrypt_table(crypto, connection, table).await?;
        }
    }
    if crypto.has_legacy_keys() {
        for field in INDEXED_FIELDS {
            recompute_index(crypto, connection, field).await?;
        }
    }
    if old_data {
        tracing::info!("stored data uses per-user encryption keys");
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct KeyRow {
    id: Uuid,
    scope: String,
    user_id: Option<Uuid>,
    household_id: Option<Uuid>,
    root_id: String,
    wrapped_key: Vec<u8>,
}

impl KeyRow {
    fn scope(&self) -> Option<KeyScope> {
        match (self.scope.as_str(), self.user_id, self.household_id) {
            ("user", Some(id), _) => Some(KeyScope::User(id)),
            ("household", _, Some(id)) => Some(KeyScope::Household(id)),
            ("instance", ..) => Some(KeyScope::Instance),
            ("index", ..) => Some(KeyScope::Index),
            ("legacy", ..) => Some(KeyScope::Legacy),
            _ => None,
        }
    }
}

const SELECT_KEYS: &str = "SELECT id, scope, user_id, household_id, root_id, wrapped_key FROM data_keys";

async fn load_keys(crypto: &Crypto, connection: &mut PgConnection) -> Result<(), KeyError> {
    let rows: Vec<KeyRow> = sqlx::query_as(SELECT_KEYS).fetch_all(&mut *connection).await?;
    let previous = crypto.previous_root();
    let unknown = rows
        .iter()
        .filter(|row| {
            row.root_id != crypto.root().id() && previous.is_none_or(|root| root.id() != row.root_id)
        })
        .count();
    if unknown > 0 {
        return Err(KeyError::WrongRootKey(unknown));
    }

    let mut rewrapped = Vec::new();
    for row in rows {
        let Some((scope, key)) = open_row(crypto, &row)? else {
            continue;
        };
        if row.root_id != crypto.root().id() {
            rewrapped.push((row.id, crypto.root().wrap(row.id, scope, &key)?));
        }
        crypto.add_key(row.id, scope, key);
    }

    if !rewrapped.is_empty() {
        let mut tx = connection.begin().await?;
        for (id, wrapped) in &rewrapped {
            sqlx::query(
                "UPDATE data_keys SET root_id = $2, wrapped_key = $3, rewrapped_at = now() WHERE id = $1",
            )
            .bind(id)
            .bind(crypto.root().id())
            .bind(wrapped)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        tracing::info!(
            keys = rewrapped.len(),
            "stored keys now use the new DATA_ENCRYPTION_KEY; DATA_ENCRYPTION_KEY_PREVIOUS can be removed"
        );
    }
    Ok(())
}

/// A damaged user or household key only affects that owner, so it is reported
/// and skipped. The server can't work without the shared keys.
fn open_row(crypto: &Crypto, row: &KeyRow) -> Result<Option<(KeyScope, crate::key_wrap::KeyBytes)>, KeyError> {
    let Some(scope) = row.scope() else {
        tracing::error!(key_id = %row.id, "stored key has no valid owner");
        return Ok(None);
    };
    let root = match crypto.previous_root() {
        Some(previous) if previous.id() == row.root_id => previous,
        _ => crypto.root(),
    };
    match root.unwrap(row.id, scope, &row.wrapped_key) {
        Ok(key) => Ok(Some((scope, key))),
        Err(_) if matches!(scope, KeyScope::Instance | KeyScope::Index) => {
            Err(KeyError::DamagedKey(scope.name()))
        }
        Err(error) => {
            tracing::error!(key_id = %row.id, scope = scope.name(), ?error, "stored key can't be opened");
            Ok(None)
        }
    }
}

/// New data exists but the keys it needs don't: creating new ones would hide
/// that the database is incomplete.
async fn refuse_if_keys_are_missing(connection: &mut PgConnection) -> Result<(), KeyError> {
    let new_format: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE substring(profile_ciphertext FROM 1 FOR 6) = 'PPENC2'::bytea)",
    )
    .fetch_one(connection)
    .await?;
    if new_format {
        Err(KeyError::MissingKeys)
    } else {
        Ok(())
    }
}

/// Looks for data in the old format and stores the root key that opens it as
/// a legacy key. Returns whether there is such data. Fails if no configured key
/// opens any of it.
async fn find_legacy_roots(crypto: &Crypto, connection: &mut PgConnection) -> Result<bool, KeyError> {
    let mut found = false;
    let mut opened = false;
    for table in ENCRYPTED_TABLES {
        let EncryptedTable { table, column, context, .. } = table;
        let samples: Vec<Vec<u8>> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT {column} FROM {table} WHERE substring({column} FROM 1 FOR 6) = 'PPENC1'::bytea LIMIT {SAMPLE_SIZE}"
        )))
        .fetch_all(&mut *connection)
        .await?;

        for sample in &samples {
            found = true;
            for root in [Some(crypto.root()), crypto.previous_root()].into_iter().flatten() {
                if opens_legacy_payload(root.bytes(), context, sample) {
                    opened = true;
                    if !crypto.is_legacy_key(root.bytes()) {
                        store_key(crypto, connection, KeyScope::Legacy, root.bytes().clone()).await?;
                    }
                }
            }
        }
    }
    // With a legacy key already stored, what is left is unreadable rows that an
    // earlier upgrade skipped and reported.
    if found && !opened && !crypto.has_legacy_keys() {
        return Err(KeyError::WrongRootKeyForOldData);
    }
    Ok(found && crypto.has_legacy_keys())
}

/// Only for owners whose own row is still in the old format. An owner with new
/// data and no key has had the key removed, and must not get another one.
async fn create_owner_keys(crypto: &Crypto, connection: &mut PgConnection) -> Result<(), KeyError> {
    let users: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM users
        WHERE erased_at IS NULL
          AND substring(profile_ciphertext FROM 1 FOR 6) = 'PPENC1'::bytea
          AND NOT EXISTS (SELECT 1 FROM data_keys WHERE user_id = users.id)
        "#,
    )
    .fetch_all(&mut *connection)
    .await?;
    let households: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id FROM households
        WHERE substring(name_ciphertext FROM 1 FOR 6) = 'PPENC1'::bytea
          AND NOT EXISTS (SELECT 1 FROM data_keys WHERE household_id = households.id)
        "#,
    )
    .fetch_all(&mut *connection)
    .await?;

    let scopes = users
        .into_iter()
        .map(KeyScope::User)
        .chain(households.into_iter().map(KeyScope::Household));
    for scope in scopes {
        create_key(crypto, connection, scope).await?;
    }
    Ok(())
}

async fn reencrypt_table(
    crypto: &Crypto,
    connection: &mut PgConnection,
    table: &EncryptedTable,
) -> Result<(), KeyError> {
    let EncryptedTable { table, column, context, user, household, join } = table;
    let select = format!(
        r#"
        SELECT t.id, t.{column}, ({user})::uuid, ({household})::uuid
        FROM {table} t {join}
        WHERE t.id > $1 AND substring(t.{column} FROM 1 FOR 6) = 'PPENC1'::bytea
        ORDER BY t.id
        LIMIT {BATCH_SIZE}
        "#
    );
    // Comparing with the old value keeps a change made in the meantime.
    let update = format!("UPDATE {table} SET {column} = $2 WHERE id = $1 AND {column} = $3");

    let (mut done, mut unreadable) = (0u64, 0u64);
    let mut last = Uuid::nil();
    loop {
        let rows: Vec<(Uuid, Vec<u8>, Option<Uuid>, Option<Uuid>)> =
            sqlx::query_as(AssertSqlSafe(select.as_str())).bind(last).fetch_all(&mut *connection).await?;
        let Some(row) = rows.last() else {
            break;
        };
        last = row.0;

        let mut tx = connection.begin().await?;
        for (id, old, user, household) in &rows {
            let scope = match (household, user) {
                (Some(household), _) => KeyScope::Household(*household),
                (None, Some(user)) => KeyScope::User(*user),
                (None, None) => KeyScope::Instance,
            };
            match crypto.reencrypt(scope, context, old) {
                Ok(new) => {
                    done += sqlx::query(AssertSqlSafe(update.as_str()))
                        .bind(id)
                        .bind(new)
                        .bind(old)
                        .execute(&mut *tx)
                        .await?
                        .rows_affected();
                }
                // Already unreadable before the upgrade. Keep it as it is.
                Err(_) => unreadable += 1,
            }
        }
        tx.commit().await?;
    }

    if done > 0 {
        tracing::info!(table, rows = done, "re-encrypted");
    }
    if unreadable > 0 {
        tracing::warn!(table, rows = unreadable, "rows could not be decrypted and were left unchanged");
    }
    Ok(())
}

async fn recompute_index(
    crypto: &Crypto,
    connection: &mut PgConnection,
    field: &IndexedField,
) -> Result<(), KeyError> {
    let IndexedField { table, index_column, index_context, payload_column, payload_context, field } = field;
    let select = format!(
        r#"
        SELECT id, {payload_column}, {index_column}
        FROM {table}
        WHERE id > $1 AND {index_column} NOT LIKE '{INDEX_PREFIX}%'
        ORDER BY id
        LIMIT {BATCH_SIZE}
        "#
    );
    let update = format!("UPDATE {table} SET {index_column} = $2 WHERE id = $1 AND {index_column} = $3");

    let mut last = Uuid::nil();
    loop {
        let rows: Vec<(Uuid, Vec<u8>, String)> =
            sqlx::query_as(AssertSqlSafe(select.as_str())).bind(last).fetch_all(&mut *connection).await?;
        let Some(row) = rows.last() else {
            return Ok(());
        };
        last = row.0;

        let mut tx = connection.begin().await?;
        for (id, payload, old) in &rows {
            let Ok(payload) = crypto.decrypt_json::<serde_json::Value>(payload_context, payload) else {
                continue;
            };
            let Some(value) = payload.get(field).and_then(serde_json::Value::as_str) else {
                continue;
            };
            sqlx::query(AssertSqlSafe(update.as_str()))
                .bind(id)
                .bind(crypto.blind_index(index_context, value)?)
                .bind(old)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
    }
}

/// Picks up keys created or deleted by another backend process.
pub fn spawn_key_refresh(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = interval(REFRESH_INTERVAL);
        loop {
            ticker.tick().await;
            if let Err(error) = refresh(&state.crypto, &state.pool).await {
                tracing::warn!(%error, "failed to refresh data keys");
            }
        }
    });
}

async fn refresh(crypto: &Crypto, pool: &PgPool) -> Result<(), KeyError> {
    let known = crypto.key_ids();
    let stored: HashSet<Uuid> = sqlx::query_scalar("SELECT id FROM data_keys")
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect();
    let missing: Vec<Uuid> = stored.difference(&known).copied().collect();
    if !missing.is_empty() {
        let rows: Vec<KeyRow> = sqlx::query_as(AssertSqlSafe(format!("{SELECT_KEYS} WHERE id = ANY($1)")))
            .bind(&missing)
            .fetch_all(pool)
            .await?;
        for row in &rows {
            if let Some((scope, key)) = open_row(crypto, row)? {
                crypto.add_key(row.id, scope, key);
            }
        }
    }
    crypto.retain(&stored);
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::{
        extract::{Path, State},
        Json,
    };
    use serde_json::{json, Value};

    use super::*;
    use crate::{
        api::{account, foods, households, shopping_lists},
        auth::{find_user_by_id, hash_password, AuthenticatedUser, UserDto},
        config::DEFAULT_DEV_DATA_ENCRYPTION_KEY as PLACEHOLDER_KEY,
        crypto::legacy,
        erasure::{purge_erased_users, PurgeOutcome},
        test_support::{delete_test_user, insert_test_user, TestDatabase},
    };

    const OLD_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
    const NEW_KEY: &str = "CAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAg=";
    const BRIDGE_TOKEN: &str = "pp_hb_old-token";
    const INVITE_TOKEN: &str = "old-invitation";

    struct OldData {
        owner: Uuid,
        member: Uuid,
        household: Uuid,
    }

    /// Fills every encrypted table with rows as the previous version wrote them.
    async fn insert_old_data(pool: &PgPool, key: &str) -> OldData {
        let data = OldData { owner: Uuid::new_v4(), member: Uuid::new_v4(), household: Uuid::new_v4() };
        let payload = |context: &str, value: Value| legacy::encrypt_json(key, context, &value);

        for (id, email, role) in [(data.owner, "owner@example.com", "admin"), (data.member, "member@example.com", "member")] {
            sqlx::query(
                "INSERT INTO users (id, email_blind_index, profile_ciphertext, password_hash, role, is_active, health_data_consent) VALUES ($1, $2, $3, $4, $5, true, true)",
            )
            .bind(id)
            .bind(legacy::blind_index(key, "users.email.v1", email))
            .bind(payload("users.profile.v1", json!({ "email": email, "display_name": role, "weight_kg": 81.5 })))
            .bind(hash_password("test-password-123").unwrap())
            .bind(role)
            .execute(pool)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO households (id, name_ciphertext) VALUES ($1, $2)")
            .bind(data.household)
            .bind(payload("households.name.v1", json!({ "name": "Home" })))
            .execute(pool)
            .await
            .unwrap();
        for (user, role) in [(data.owner, "owner"), (data.member, "member")] {
            sqlx::query("INSERT INTO household_members (household_id, user_id, role) VALUES ($1, $2, $3)")
                .bind(data.household)
                .bind(user)
                .bind(role)
                .execute(pool)
                .await
                .unwrap();
        }

        // Enough meals for more than one batch.
        for number in 0..BATCH_SIZE + 5 {
            sqlx::query("INSERT INTO meal_logs (user_id, logged_date, entry_ciphertext) VALUES ($1, '2026-06-01', $2)")
                .bind(data.owner)
                .bind(payload("meal_logs.entry.v1", json!({ "marker": "meal", "number": number })))
                .execute(pool)
                .await
                .unwrap();
        }
        // Statements with only an owner ($1) and a payload ($2).
        for (sql, owner, context) in [
            ("INSERT INTO goals (user_id, goal_ciphertext) VALUES ($1, $2)", data.owner, "goals.current.v1"),
            ("INSERT INTO health_connections (user_id, provider_id, status, config_ciphertext) VALUES ($1, 'samsung_health', 'connected', $2)", data.owner, "health.connections.v1"),
            ("INSERT INTO food_entry_drafts (user_id, source, status, draft_ciphertext) VALUES ($1, 'ocr', 'pending', $2)", data.owner, "food_entry_drafts.v1"),
            ("INSERT INTO recipes (user_id, visibility, status, recipe_ciphertext) VALUES ($1, 'private', 'active', $2)", data.owner, "recipes.recipe.v1"),
            ("INSERT INTO recipe_leftovers (user_id, leftover_ciphertext) VALUES ($1, $2)", data.owner, "recipe_leftovers.leftover.v1"),
            ("INSERT INTO pantry_items (user_id, visibility, status, item_ciphertext) VALUES ($1, 'private', 'active', $2)", data.owner, "pantry_items.item.v1"),
            ("INSERT INTO shopping_lists (user_id, visibility, status, list_ciphertext) VALUES ($1, 'private', 'active', $2)", data.owner, "shopping_lists.list.v1"),
            ("INSERT INTO household_shared_meals (household_id, meal_date, meal_ciphertext) VALUES ($1, '2026-06-01', $2)", data.household, "household_shared_meals.v1"),
            ("INSERT INTO household_recipes (household_id, recipe_ciphertext) VALUES ($1, $2)", data.household, "household_recipes.v1"),
            ("INSERT INTO household_challenges (household_id, metric, start_date, end_date, target_value, challenge_ciphertext) VALUES ($1, 'steps', '2026-06-01', '2026-06-30', 10, $2)", data.household, "household_challenges.v1"),
        ] {
            sqlx::query(sql)
                .bind(owner)
                .bind(payload(context, json!({ "name": context })))
                .execute(pool)
                .await
                .unwrap_or_else(|error| panic!("{context}: {error}"));
        }
        // Shared versions, written by the member.
        for (sql, context) in [
            ("INSERT INTO pantry_items (user_id, household_id, visibility, status, item_ciphertext) VALUES ($1, $2, 'household', 'active', $3)", "pantry_items.item.v1"),
            ("INSERT INTO recipes (user_id, household_id, visibility, status, recipe_ciphertext) VALUES ($1, $2, 'household', 'active', $3)", "recipes.recipe.v1"),
            ("INSERT INTO shopping_lists (user_id, household_id, visibility, status, list_ciphertext) VALUES ($1, $2, 'household', 'active', $3)", "shopping_lists.list.v1"),
        ] {
            sqlx::query(sql)
                .bind(data.member)
                .bind(data.household)
                .bind(payload(context, json!({ "name": "shared" })))
                .execute(pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO shopping_list_items (shopping_list_id, item_ciphertext) SELECT id, $1 FROM shopping_lists")
            .bind(payload("shopping_lists.item.v1", json!({ "name": "Milk" })))
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO household_challenge_checkins (challenge_id, user_id, checkin_date, value_ciphertext) SELECT id, $1, '2026-06-02', $2 FROM household_challenges")
            .bind(data.member)
            .bind(payload("household_challenge_checkins.v1", json!({ "value": 5.0 })))
            .execute(pool)
            .await
            .unwrap();
        for (visibility, household, barcode) in [("local", None, "111111"), ("household", Some(data.household), "222222"), ("instance", None, "333333")] {
            sqlx::query("INSERT INTO foods (owner_user_id, household_id, barcode_blind_index, food_ciphertext, source, visibility, created_by) VALUES ($1, $2, $3, $4, 'user', $5, $1)")
                .bind(data.owner)
                .bind(household)
                .bind(legacy::blind_index(key, "foods.barcode.v1", barcode))
                .bind(payload("foods.private.v1", json!({
                    "barcode": barcode, "name": visibility, "serving_size_amount": 100.0, "serving_size_unit": "g",
                    "calories_per_serving": 50.0, "protein_g": 1.0, "carbs_g": 1.0, "fat_g": 1.0, "fiber_g": 0.0,
                    "sugar_g": 0.0, "sodium_mg": 0.0
                })))
                .bind(visibility)
                .execute(pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO planned_meals (user_id, household_id, recipe_id, planned_date, status, plan_ciphertext) SELECT $1, $2, id, '2026-06-03', 'planned', $3 FROM recipes WHERE visibility = 'household'")
            .bind(data.owner)
            .bind(data.household)
            .bind(payload("planned_meals.plan.v1", json!({ "meal_type": "dinner" })))
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO health_samples (user_id, provider_id, recorded_date, source_sample_id_blind_index, sample_ciphertext) VALUES ($1, 'samsung_health', '2026-06-01', $2, $3)")
            .bind(data.owner)
            .bind(legacy::blind_index(key, "health.source_sample_id.v1", "samsung_health:weight-1"))
            .bind(payload("health.samples.v1", json!({
                "kind": "weight", "value": 81.5, "unit": "kg", "recorded_at": "2026-06-01T08:00:00Z", "metadata": {}
            })))
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO health_bridge_tokens (user_id, provider_id, token_blind_index, token_ciphertext, expires_at) VALUES ($1, 'samsung_health', $2, $3, now() + interval '1 day')")
            .bind(data.owner)
            .bind(legacy::blind_index(key, "health.bridge_token.v1", BRIDGE_TOKEN))
            .bind(payload("health.bridge_tokens.v1", json!({ "label": "Phone", "scopes": [] })))
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO account_invitations (created_by, invited_email_blind_index, token_blind_index, invite_ciphertext, expires_at) VALUES ($1, $2, $3, $4, now() + interval '1 day')")
            .bind(data.owner)
            .bind(legacy::blind_index(key, "users.email.v1", "guest@example.com"))
            .bind(legacy::blind_index(key, "auth.invitation_token.v1", INVITE_TOKEN))
            .bind(payload("auth.invitations.v1", json!({ "invited_email": "guest@example.com", "note": null })))
            .execute(pool)
            .await
            .unwrap();
        data
    }

    /// Payload of every row in every encrypted table, with the owner the table
    /// definitions say it should have.
    async fn all_rows(pool: &PgPool) -> Vec<(&'static EncryptedTable, KeyScope, Vec<u8>)> {
        let mut rows = Vec::new();
        for table in ENCRYPTED_TABLES {
            let EncryptedTable { table: name, column, user, household, join, .. } = table;
            let found: Vec<(Vec<u8>, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT t.{column}, ({user})::uuid, ({household})::uuid FROM {name} t {join} ORDER BY t.id"
            )))
            .fetch_all(pool)
            .await
            .unwrap();
            assert!(!found.is_empty(), "{name} has no test data");
            rows.extend(found.into_iter().map(|(payload, user, household)| {
                let scope = household
                    .map(KeyScope::Household)
                    .or(user.map(KeyScope::User))
                    .unwrap_or(KeyScope::Instance);
                (table, scope, payload)
            }));
        }
        rows
    }

    async fn key_scope_of(pool: &PgPool, payload: &[u8]) -> KeyScope {
        assert_eq!(&payload[..6], b"PPENC2");
        let row: KeyRow = sqlx::query_as(AssertSqlSafe(format!("{SELECT_KEYS} WHERE id = $1")))
            .bind(Uuid::from_slice(&payload[6..22]).unwrap())
            .fetch_one(pool)
            .await
            .expect("payload should name a stored key");
        row.scope().unwrap()
    }

    async fn assert_rows_use_their_owners_keys(state: &AppState) {
        for (table, scope, payload) in all_rows(&state.pool).await {
            assert_eq!(key_scope_of(&state.pool, &payload).await, scope, "{}", table.table);
            state
                .crypto
                .decrypt_json::<Value>(table.context, &payload)
                .unwrap_or_else(|error| panic!("{}: {error}", table.table));
        }
    }

    async fn auth_for(state: &AppState, id: Uuid) -> AuthenticatedUser {
        let user: UserDto = find_user_by_id(state, id).await.unwrap().into();
        AuthenticatedUser { user }
    }

    async fn assert_old_data_works(state: &AppState, data: &OldData) {
        let email = state.crypto.blind_index("users.email.v1", "Owner@example.com").unwrap();
        let found: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email_blind_index = $1")
            .bind(email)
            .fetch_optional(&state.pool)
            .await
            .unwrap();
        assert_eq!(found, Some(data.owner), "sign-in should find the user");

        let owner = auth_for(state, data.owner).await;
        assert_eq!(owner.user.weight_kg, Some(81.5));
        for barcode in ["111111", "222222", "333333"] {
            let food = foods::find_by_barcode(State(state.clone()), AuthenticatedUser { user: owner.user.clone() }, Path(barcode.into()))
                .await
                .unwrap_or_else(|error| panic!("barcode {barcode}: {}", error.message));
            assert_eq!(food.0.barcode.as_deref(), Some(barcode));
        }
        let export = account::export_account(State(state.clone()), owner).await.unwrap().0;
        let sections = &export["data"];
        assert_eq!(sections["meal_logs"].as_array().unwrap().len() as i64, BATCH_SIZE + 5);
        assert_eq!(sections["household_memberships"][0]["household"]["name"], "Home");
        assert_eq!(sections["health_samples"][0]["sample"]["value"], 81.5);
        for section in ["goals", "foods", "pantry_items", "recipes", "shopping_lists", "planned_meals", "recipe_leftovers", "health_connections", "food_entry_drafts"] {
            assert!(!sections[section].as_array().unwrap().is_empty(), "{section}");
        }
        for (context, token, table) in [
            ("health.bridge_token.v1", BRIDGE_TOKEN, "health_bridge_tokens"),
            ("auth.invitation_token.v1", INVITE_TOKEN, "account_invitations"),
        ] {
            let found: i64 = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM {table} WHERE token_blind_index = ANY($1)")))
                .bind(state.crypto.token_indexes(context, token).unwrap())
                .fetch_one(&state.pool)
                .await
                .unwrap();
            assert_eq!(found, 1, "{table}");
        }
    }

    #[tokio::test]
    async fn upgrades_a_database_from_the_previous_version() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, OLD_KEY).await;

        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert_rows_use_their_owners_keys(&state).await;
        assert_old_data_works(&state, &data).await;
        let (users, with_key, erased): (i64, i64, i64) = sqlx::query_as(
            "SELECT count(*), count(k.id), count(u.erased_at) FROM users u LEFT JOIN data_keys k ON k.user_id = u.id",
        )
        .fetch_one(&state.pool)
        .await
        .unwrap();
        assert_eq!((users, with_key, erased), (2, 2, 0), "everyone has a key and nobody is marked as erased");
        assert_eq!(purge_erased_users(&state, true).await.unwrap(), PurgeOutcome::NotDue);

        // The next start has nothing left to do and reads the same keys.
        let before = all_rows(&state.pool).await;
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        for (old, new) in before.iter().zip(all_rows(&state.pool).await) {
            assert!(old.2 == new.2, "{} was written again", new.0.table);
        }
        assert_old_data_works(&state, &data).await;
        database.remove().await;
    }

    #[tokio::test]
    async fn erased_users_are_not_removed_before_the_upgrade_is_done() {
        let Some(database) = TestDatabase::create().await else { return };
        insert_old_data(&database.pool, OLD_KEY).await;
        let state = database.state(OLD_KEY, None);
        sqlx::query("UPDATE maintenance_jobs SET last_run_at = now() - interval '31 days'")
            .execute(&database.pool)
            .await
            .unwrap();
        assert_eq!(purge_erased_users(&state, true).await.unwrap(), PurgeOutcome::Upgrading);

        prepare(&state.crypto, &state.pool).await.unwrap();
        let outcome = purge_erased_users(&state, true).await.unwrap();
        assert_eq!(outcome, PurgeOutcome::Done { removed: 0, unexplained: vec![] });
        database.remove().await;
    }

    #[tokio::test]
    async fn an_interrupted_upgrade_continues_at_the_next_start() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, OLD_KEY).await;
        sqlx::raw_sql(
            "CREATE FUNCTION fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE 'interrupted'; END $$;
             CREATE TRIGGER fail BEFORE UPDATE ON recipes FOR EACH ROW EXECUTE FUNCTION fail();",
        )
        .execute(&database.pool)
        .await
        .unwrap();
        let state = database.state(OLD_KEY, None);
        assert!(matches!(prepare(&state.crypto, &state.pool).await, Err(KeyError::Database(_))));
        let formats: Vec<bool> = all_rows(&database.pool).await.iter().map(|row| row.2.starts_with(b"PPENC2")).collect();
        assert!(formats.contains(&true) && formats.contains(&false));

        sqlx::raw_sql("DROP TRIGGER fail ON recipes").execute(&database.pool).await.unwrap();
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert_rows_use_their_owners_keys(&state).await;
        assert_old_data_works(&state, &data).await;
        database.remove().await;
    }

    #[tokio::test]
    async fn a_wrong_key_stops_the_start_without_changing_anything() {
        let Some(database) = TestDatabase::create().await else { return };
        insert_old_data(&database.pool, OLD_KEY).await;
        let before = all_rows(&database.pool).await;

        let state = database.state(NEW_KEY, Some(PLACEHOLDER_KEY));
        let error = prepare(&state.crypto, &state.pool).await.unwrap_err();
        assert!(matches!(error, KeyError::WrongRootKeyForOldData), "{error}");
        let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM data_keys").fetch_one(&database.pool).await.unwrap();
        assert_eq!(keys, 0);
        for (old, new) in before.iter().zip(all_rows(&database.pool).await) {
            assert!(old.2 == new.2);
        }

        // The same after the upgrade.
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        let state = database.state(NEW_KEY, None);
        let error = prepare(&state.crypto, &state.pool).await.unwrap_err();
        assert!(matches!(error, KeyError::WrongRootKey(_)), "{error}");
        database.remove().await;
    }

    #[tokio::test]
    async fn replaces_the_built_in_key_of_early_servers() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, PLACEHOLDER_KEY).await;
        let state = database.state(NEW_KEY, Some(PLACEHOLDER_KEY));
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert_rows_use_their_owners_keys(&state).await;

        // The old key is no longer needed in the configuration.
        let state = database.state(NEW_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert_old_data_works(&state, &data).await;
        database.remove().await;
    }

    #[tokio::test]
    async fn replaces_the_root_key_without_touching_the_data() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, OLD_KEY).await;
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        let before = all_rows(&database.pool).await;

        let state = database.state(NEW_KEY, Some(OLD_KEY));
        prepare(&state.crypto, &state.pool).await.unwrap();
        for (old, new) in before.iter().zip(all_rows(&database.pool).await) {
            assert!(old.2 == new.2);
        }
        let state = database.state(NEW_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert_old_data_works(&state, &data).await;

        let state = database.state(OLD_KEY, None);
        assert!(matches!(prepare(&state.crypto, &state.pool).await, Err(KeyError::WrongRootKey(_))));
        database.remove().await;
    }

    #[tokio::test]
    async fn leaves_unreadable_rows_and_still_starts() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, OLD_KEY).await;
        let damaged = legacy::encrypt_json(NEW_KEY, "goals.current.v1", &json!({}));
        sqlx::query("INSERT INTO goals (user_id, goal_ciphertext) VALUES ($1, $2)")
            .bind(data.member)
            .bind(&damaged)
            .execute(&database.pool)
            .await
            .unwrap();
        for _ in 0..2 {
            let state = database.state(OLD_KEY, None);
            prepare(&state.crypto, &state.pool).await.unwrap();
            let stored: Vec<u8> = sqlx::query_scalar("SELECT goal_ciphertext FROM goals WHERE user_id = $1")
                .bind(data.member)
                .fetch_one(&database.pool)
                .await
                .unwrap();
            assert_eq!(stored, damaged);
            assert_old_data_works(&state, &data).await;
        }
        database.remove().await;
    }

    #[tokio::test]
    async fn a_removed_user_key_is_not_created_again() {
        let Some(database) = TestDatabase::create().await else { return };
        let data = insert_old_data(&database.pool, OLD_KEY).await;
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();

        sqlx::query("DELETE FROM data_keys WHERE user_id = $1")
            .bind(data.member)
            .execute(&database.pool)
            .await
            .unwrap();
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        assert!(!state.crypto.has_key(KeyScope::User(data.member)));
        assert!(find_user_by_id(&state, data.member).await.is_err());
        assert_old_data_works(&state, &data).await;

        // All keys gone: an incomplete database, not a new one.
        sqlx::query("DELETE FROM data_keys").execute(&database.pool).await.unwrap();
        let state = database.state(OLD_KEY, None);
        assert!(matches!(prepare(&state.crypto, &state.pool).await, Err(KeyError::MissingKeys)));
        database.remove().await;
    }

    #[tokio::test]
    async fn another_process_picks_up_and_drops_keys() {
        let Some(database) = TestDatabase::create().await else { return };
        let (first, second) = (database.state(OLD_KEY, None), database.state(OLD_KEY, None));
        prepare(&first.crypto, &first.pool).await.unwrap();
        prepare(&second.crypto, &second.pool).await.unwrap();
        let user = insert_test_user(&first, "new").await;
        assert!(!second.crypto.has_key(KeyScope::User(user.id)));
        refresh(&second.crypto, &second.pool).await.unwrap();
        assert!(find_user_by_id(&second, user.id).await.is_ok());
        delete_test_user(&first, user.id).await;
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM data_keys WHERE user_id = $1")
            .bind(user.id)
            .fetch_one(&database.pool)
            .await
            .unwrap();
        assert_eq!(stored, 0, "deleting a user deletes the key");
        database.remove().await;
    }

    #[tokio::test]
    async fn sharing_changes_the_key_and_deleting_the_account_removes_it() {
        let Some(database) = TestDatabase::create().await else { return };
        let state = database.state(OLD_KEY, None);
        prepare(&state.crypto, &state.pool).await.unwrap();
        let user = insert_test_user(&state, "sharing").await;
        let auth = || AuthenticatedUser { user: user.clone() };
        let household = households::create_household(
            State(state.clone()),
            auth(),
            Json(serde_json::from_value(json!({ "name": "Home" })).unwrap()),
        )
        .await
        .unwrap()
        .0
        .id;

        let food = foods::create_food(
            State(state.clone()),
            auth(),
            Json(serde_json::from_value(json!({
                "name": "Oats", "serving_size_amount": 100.0, "serving_size_unit": "g",
                "calories_per_serving": 380.0, "protein_g": 13.0, "carbs_g": 60.0, "fat_g": 7.0
            })).unwrap()),
        )
        .await
        .unwrap()
        .0;
        let list = shopping_lists::create_shopping_list_for_user(
            &state,
            user.id,
            serde_json::from_value(json!({ "name": "Groceries" })).unwrap(),
        )
        .await
        .unwrap();
        shopping_lists::add_shopping_list_item_for_user(
            &state,
            user.id,
            list.id,
            serde_json::from_value(json!({ "name": "Milk" })).unwrap(),
        )
        .await
        .unwrap();

        let payloads = || async {
            let food: Vec<u8> = sqlx::query_scalar("SELECT food_ciphertext FROM foods").fetch_one(&state.pool).await.unwrap();
            let list: Vec<u8> = sqlx::query_scalar("SELECT list_ciphertext FROM shopping_lists").fetch_one(&state.pool).await.unwrap();
            let item: Vec<u8> = sqlx::query_scalar("SELECT item_ciphertext FROM shopping_list_items").fetch_one(&state.pool).await.unwrap();
            [food, list, item]
        };
        for payload in payloads().await {
            assert_eq!(key_scope_of(&state.pool, &payload).await, KeyScope::User(user.id));
        }

        let sharing = json!({ "visibility": "household", "household_id": household });
        let shared = foods::share_food(State(state.clone()), auth(), Path(food.id), Json(serde_json::from_value(sharing.clone()).unwrap()))
            .await
            .unwrap()
            .0;
        assert_eq!((shared.name.as_str(), shared.visibility.as_str()), ("Oats", "household"));
        let shared = shopping_lists::update_shopping_list(
            State(state.clone()),
            auth(),
            Path(list.id),
            Json(serde_json::from_value(sharing).unwrap()),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(shared.items[0].name, "Milk");
        for payload in payloads().await {
            assert_eq!(key_scope_of(&state.pool, &payload).await, KeyScope::Household(household));
        }

        account::delete_account(
            State(state.clone()),
            auth(),
            Json(serde_json::from_value(json!({ "password": "test-password-123", "confirmation": "DELETE" })).unwrap()),
        )
        .await
        .unwrap();
        let left: Vec<String> = sqlx::query_scalar("SELECT scope FROM data_keys ORDER BY scope").fetch_all(&state.pool).await.unwrap();
        assert_eq!(left, ["index", "instance"]);
        let foods: i64 = sqlx::query_scalar("SELECT count(*) FROM foods").fetch_one(&state.pool).await.unwrap();
        assert_eq!(foods, 0, "foods of a removed household are removed with it");
        assert!(!state.crypto.has_key(KeyScope::User(user.id)) && !state.crypto.has_key(KeyScope::Household(household)));
        database.remove().await;
    }
}
