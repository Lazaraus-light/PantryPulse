use std::env;

use serde::Serialize;

pub const DEFAULT_DEV_DATA_ENCRYPTION_KEY: &str =
    "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

#[derive(Clone)]
pub struct Config {
    pub app_mode: String,
    pub backend_host: String,
    pub backend_port: u16,
    pub database_url: String,
    pub data_encryption_key: String,
    /// The key that `data_encryption_key` replaces. Only needed until the
    /// server has started once with the new key.
    pub data_encryption_key_previous: Option<String>,
    pub jwt_secret: String,
    pub jwt_expiration_seconds: i64,
    pub cors_allowed_origins: Vec<String>,
    pub max_request_body_bytes: usize,
    pub altcha_hmac_secret: String,
    pub altcha_hmac_key_secret: String,
    pub auth_rate_limit_window_seconds: i64,
    pub auth_register_rate_limit_attempts: i64,
    pub auth_login_rate_limit_attempts: i64,
    pub auth_altcha_rate_limit_attempts: i64,
    pub auth_invitation_rate_limit_attempts: i64,
    pub barcode_lookup_rate_limit_attempts: i64,
    pub ocr_draft_rate_limit_attempts: i64,
    pub ai_draft_rate_limit_attempts: i64,
    pub external_recipe_rate_limit_attempts: i64,
    pub health_sample_rate_limit_attempts: i64,
    pub health_sync_rate_limit_attempts: i64,
    pub account_export_rate_limit_attempts: i64,
    pub account_import_rate_limit_attempts: i64,
    pub run_migrations: bool,
    /// Where the record of erased accounts is kept, outside the database.
    pub erasure_record_dir: String,
    pub registration_mode: String,
    pub allow_public_registration: bool,
    pub features: FeatureFlags,
    pub ai_provider_mode: String,
    pub ai_provider_endpoint: Option<String>,
    pub themealdb_api_key: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FeatureFlags {
    pub federation_enabled: bool,
    pub health_connect_enabled: bool,
    pub samsung_health_enabled: bool,
    pub apple_health_enabled: bool,
    pub garmin_enabled: bool,
    pub ocr_enabled: bool,
    pub ai_assist_enabled: bool,
    pub recipe_providers_enabled: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let app_mode = read_string("APP_MODE", "local");
        let jwt_secret = read_string("JWT_SECRET", "dev-change-me");
        if jwt_secret == "dev-change-me" && app_mode == "production" {
            return Err(ConfigError::Invalid(
                "JWT_SECRET must be set in production".to_string(),
            ));
        }

        let data_encryption_key =
            read_string("DATA_ENCRYPTION_KEY", DEFAULT_DEV_DATA_ENCRYPTION_KEY);
        if data_encryption_key == DEFAULT_DEV_DATA_ENCRYPTION_KEY && app_mode == "production" {
            return Err(ConfigError::Invalid(
                "DATA_ENCRYPTION_KEY must be set in production".to_string(),
            ));
        }

        Ok(Self {
            app_mode: app_mode.clone(),
            backend_host: read_string("BACKEND_HOST", "0.0.0.0"),
            backend_port: read_parse("BACKEND_PORT", 8080)?,
            database_url: env::var("DATABASE_URL").map_err(|_| {
                ConfigError::Missing("DATABASE_URL is required for the backend".to_string())
            })?,
            data_encryption_key,
            data_encryption_key_previous: read_optional_string("DATA_ENCRYPTION_KEY_PREVIOUS"),
            altcha_hmac_secret: read_optional_string("ALTCHA_HMAC_SECRET")
                .unwrap_or_else(|| format!("pantrypulse-altcha-signature-v1:{jwt_secret}")),
            altcha_hmac_key_secret: read_optional_string("ALTCHA_HMAC_KEY_SECRET")
                .unwrap_or_else(|| format!("pantrypulse-altcha-key-v1:{jwt_secret}")),
            jwt_secret,
            jwt_expiration_seconds: read_parse("JWT_EXPIRATION_SECONDS", 86_400)?,
            cors_allowed_origins: read_cors_allowed_origins(&app_mode),
            max_request_body_bytes: read_parse("MAX_REQUEST_BODY_BYTES", 5 * 1024 * 1024)?,
            auth_rate_limit_window_seconds: read_parse("AUTH_RATE_LIMIT_WINDOW_SECONDS", 300)?,
            auth_register_rate_limit_attempts: read_parse("AUTH_REGISTER_RATE_LIMIT_ATTEMPTS", 10)?,
            auth_login_rate_limit_attempts: read_parse("AUTH_LOGIN_RATE_LIMIT_ATTEMPTS", 10)?,
            auth_altcha_rate_limit_attempts: read_parse("AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS", 60)?,
            auth_invitation_rate_limit_attempts: read_parse(
                "AUTH_INVITATION_RATE_LIMIT_ATTEMPTS",
                10,
            )?,
            barcode_lookup_rate_limit_attempts: read_parse(
                "BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS",
                120,
            )?,
            ocr_draft_rate_limit_attempts: read_parse("OCR_DRAFT_RATE_LIMIT_ATTEMPTS", 30)?,
            ai_draft_rate_limit_attempts: read_parse("AI_DRAFT_RATE_LIMIT_ATTEMPTS", 20)?,
            external_recipe_rate_limit_attempts: read_parse(
                "EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS",
                60,
            )?,
            health_sample_rate_limit_attempts: read_parse(
                "HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS",
                120,
            )?,
            health_sync_rate_limit_attempts: read_parse("HEALTH_SYNC_RATE_LIMIT_ATTEMPTS", 20)?,
            account_export_rate_limit_attempts: read_parse(
                "ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS",
                10,
            )?,
            account_import_rate_limit_attempts: read_parse(
                "ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS",
                5,
            )?,
            run_migrations: read_bool("RUN_MIGRATIONS", true),
            erasure_record_dir: read_string("ERASURE_RECORD_DIR", "/erasures"),
            registration_mode: read_string("REGISTRATION_MODE", "first_user_then_invite"),
            allow_public_registration: read_bool("ALLOW_PUBLIC_REGISTRATION", false),
            features: FeatureFlags {
                federation_enabled: read_bool("FEDERATION_ENABLED", false),
                health_connect_enabled: read_bool("HEALTH_CONNECT_ENABLED", true),
                samsung_health_enabled: read_bool("SAMSUNG_HEALTH_ENABLED", true),
                apple_health_enabled: read_bool("APPLE_HEALTH_ENABLED", true),
                garmin_enabled: read_bool("GARMIN_ENABLED", false),
                ocr_enabled: read_bool("OCR_ENABLED", true),
                ai_assist_enabled: read_bool("AI_ASSIST_ENABLED", false),
                recipe_providers_enabled: read_bool("RECIPE_PROVIDERS_ENABLED", true),
            },
            ai_provider_mode: read_string("AI_PROVIDER_MODE", "disabled"),
            ai_provider_endpoint: env::var("AI_PROVIDER_ENDPOINT")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            themealdb_api_key: read_string("THEMEALDB_API_KEY", "1"),
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Missing(String),
    #[error("{0}")]
    Invalid(String),
}

fn read_string(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn read_optional_string(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn read_bool(key: &str, default: bool) -> bool {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

fn read_cors_allowed_origins(app_mode: &str) -> Vec<String> {
    let configured = env::var("CORS_ALLOWED_ORIGINS").ok().map(|value| {
        value
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>()
    });

    match configured {
        Some(values) => values,
        None if app_mode.eq_ignore_ascii_case("production") => Vec::new(),
        None => vec![
            "http://localhost:3000".to_string(),
            "https://localhost:3443".to_string(),
            "http://localhost:5173".to_string(),
            "http://localhost:5174".to_string(),
            "http://127.0.0.1:3000".to_string(),
            "https://127.0.0.1:3443".to_string(),
            "http://127.0.0.1:5173".to_string(),
            "http://127.0.0.1:5174".to_string(),
        ],
    }
}

fn read_parse<T>(key: &str, default: T) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
{
    match env::var(key) {
        Ok(value) => value
            .parse::<T>()
            .map_err(|_| ConfigError::Invalid(format!("{key} has an invalid value"))),
        Err(_) => Ok(default),
    }
}
