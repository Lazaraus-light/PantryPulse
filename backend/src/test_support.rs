//! Helpers shared by the tests that need a database. Those tests only run when
//! `PANTRYPULSE_TEST_DATABASE_URL` is set.

use sqlx::{postgres::PgPoolOptions, PgPool};
use uuid::Uuid;

use crate::{
    auth::{hash_password, UserDto, UserPrivateData},
    config::{Config, FeatureFlags, DEFAULT_DEV_DATA_ENCRYPTION_KEY},
    crypto::KeyScope,
    data_keys,
    state::AppState,
};

pub async fn integration_state() -> Option<AppState> {
    let database_url = std::env::var("PANTRYPULSE_TEST_DATABASE_URL").ok()?;
    let pool = migrated_pool(&database_url).await;
    let state = AppState::new(test_config(&database_url), pool).expect("test state should be valid");
    data_keys::prepare(&state.crypto, &state.pool).await.expect("keys should load");
    Some(state)
}

pub async fn migrated_pool(database_url: &str) -> PgPool {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
        .expect("test database should be reachable");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrations should run");
    pool
}

/// A member with the password `test-password-123`.
pub async fn insert_test_user(state: &AppState, label: &str) -> UserDto {
    let id = Uuid::new_v4();
    let email = format!("{label}-{id}@example.com");
    let scope = KeyScope::User(id);

    let mut tx = state.pool.begin().await.expect("transaction should start");
    data_keys::create_key(&state.crypto, &mut tx, scope)
        .await
        .expect("user key should be created");
    let profile = UserPrivateData {
        email: email.clone(),
        display_name: label.to_string(),
        weight_kg: None,
        height_cm: None,
        body_fat_percent: None,
        birth_year: None,
        sex_for_bmr: None,
    };
    sqlx::query(
        r#"
        INSERT INTO users (id, email_blind_index, profile_ciphertext, password_hash, role, is_active)
        VALUES ($1, $2, $3, $4, 'member', true)
        "#,
    )
    .bind(id)
    .bind(state.crypto.blind_index("users.email.v1", &email).expect("email should blind-index"))
    .bind(state.crypto.encrypt_json(scope, "users.profile.v1", &profile).expect("profile should encrypt"))
    .bind(hash_password("test-password-123").expect("password should hash"))
    .execute(&mut *tx)
    .await
    .expect("test user should insert");
    tx.commit().await.expect("test user should commit");

    UserDto {
        id,
        email,
        display_name: label.to_string(),
        weight_kg: None,
        height_cm: None,
        body_fat_percent: None,
        birth_year: None,
        sex_for_bmr: None,
        is_admin: false,
        must_change_password: false,
        password_changed_at: None,
        role: None,
    }
}

pub async fn delete_test_user(state: &AppState, user_id: Uuid) {
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user_id)
        .execute(&state.pool)
        .await
        .expect("test user should delete");
}

pub async fn insert_test_recipe(state: &AppState, user_id: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    let recipe = serde_json::json!({
        "name": "Owner recipe",
        "description": null,
        "servings": 2.0,
        "calories_per_serving": 350.0,
        "protein_g": 24.0,
        "carbs_g": 42.0,
        "fat_g": 10.0,
        "fiber_g": 6.0,
        "ingredients": [],
        "instructions": ["Cook"]
    });
    let ciphertext = state
        .crypto
        .encrypt_json(KeyScope::User(user_id), "recipes.recipe.v1", &recipe)
        .expect("recipe should encrypt");
    sqlx::query(
        r#"
        INSERT INTO recipes (id, user_id, visibility, status, recipe_ciphertext)
        VALUES ($1, $2, 'private', 'active', $3)
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(ciphertext)
    .execute(&state.pool)
    .await
    .expect("test recipe should insert");
    id
}

pub fn test_config(database_url: &str) -> Config {
    Config {
        app_mode: "local".to_string(),
        backend_host: "127.0.0.1".to_string(),
        backend_port: 8080,
        database_url: database_url.into(),
        data_encryption_key: DEFAULT_DEV_DATA_ENCRYPTION_KEY.to_string(),
        data_encryption_key_previous: None,
        jwt_secret: "test-secret".to_string(),
        jwt_expiration_seconds: 3600,
        cors_allowed_origins: vec!["http://localhost:5173".to_string()],
        max_request_body_bytes: 5 * 1024 * 1024,
        altcha_hmac_secret: "test-altcha-secret".to_string(),
        altcha_hmac_key_secret: "test-altcha-key-secret".to_string(),
        auth_rate_limit_window_seconds: 300,
        auth_register_rate_limit_attempts: 10,
        auth_login_rate_limit_attempts: 10,
        auth_altcha_rate_limit_attempts: 60,
        auth_invitation_rate_limit_attempts: 10,
        barcode_lookup_rate_limit_attempts: 120,
        ocr_draft_rate_limit_attempts: 30,
        ai_draft_rate_limit_attempts: 20,
        external_recipe_rate_limit_attempts: 60,
        health_sample_rate_limit_attempts: 120,
        health_sync_rate_limit_attempts: 20,
        account_export_rate_limit_attempts: 10,
        account_import_rate_limit_attempts: 5,
        run_migrations: false,
        erasure_record_dir: "/nonexistent".to_string(),
        registration_mode: "open".to_string(),
        allow_public_registration: true,
        features: FeatureFlags {
            federation_enabled: false,
            health_connect_enabled: true,
            samsung_health_enabled: true,
            apple_health_enabled: true,
            garmin_enabled: false,
            ocr_enabled: true,
            ai_assist_enabled: false,
            recipe_providers_enabled: true,
        },
        ai_provider_mode: "disabled".to_string(),
        ai_provider_endpoint: None,
        themealdb_api_key: "1".to_string(),
    }
}

/// A separate, migrated database, for tests that change the server's keys or
/// look at all rows.
pub struct TestDatabase {
    pub pool: PgPool,
    url: String,
    admin: PgPool,
    name: String,
}

impl TestDatabase {
    pub async fn create() -> Option<Self> {
        let base = std::env::var("PANTRYPULSE_TEST_DATABASE_URL").ok()?;
        let admin = PgPool::connect(&base).await.expect("test database should be reachable");
        let name = format!("pantrypulse_test_{}", Uuid::new_v4().simple());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await
            .expect("test role should be allowed to create databases");
        let (server, _) = base.rsplit_once('/').expect("database URL should have a path");
        let url = format!("{server}/{name}");
        Some(Self { pool: migrated_pool(&url).await, url, admin, name })
    }

    /// The state of a server that uses these keys, before `data_keys::prepare`.
    pub fn state(&self, key: &str, previous: Option<&str>) -> AppState {
        let config = Config {
            data_encryption_key: key.to_string(),
            data_encryption_key_previous: previous.map(str::to_string),
            ..test_config(&self.url)
        };
        AppState::new(config, self.pool.clone()).expect("test state should be valid")
    }

    pub async fn remove(self) {
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP DATABASE {} WITH (FORCE)", self.name)))
            .execute(&self.admin)
            .await
            .expect("test database should be removed");
    }
}
