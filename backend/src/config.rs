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
    pub jwt_secret: String,
    pub jwt_expiration_seconds: i64,
    pub run_migrations: bool,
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
            app_mode,
            backend_host: read_string("BACKEND_HOST", "0.0.0.0"),
            backend_port: read_parse("BACKEND_PORT", 8080)?,
            database_url: env::var("DATABASE_URL").map_err(|_| {
                ConfigError::Missing("DATABASE_URL is required for the backend".to_string())
            })?,
            data_encryption_key,
            jwt_secret,
            jwt_expiration_seconds: read_parse("JWT_EXPIRATION_SECONDS", 604_800)?,
            run_migrations: read_bool("RUN_MIGRATIONS", true),
            registration_mode: read_string("REGISTRATION_MODE", "first_user_then_invite"),
            allow_public_registration: read_bool("ALLOW_PUBLIC_REGISTRATION", false),
            features: FeatureFlags {
                federation_enabled: read_bool("FEDERATION_ENABLED", false),
                health_connect_enabled: read_bool("HEALTH_CONNECT_ENABLED", true),
                samsung_health_enabled: read_bool("SAMSUNG_HEALTH_ENABLED", true),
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

fn read_bool(key: &str, default: bool) -> bool {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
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
