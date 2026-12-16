use sqlx::PgPool;

use crate::{
    config::Config,
    crypto::{Crypto, CryptoError},
};

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub crypto: Crypto,
    pub pool: PgPool,
    /// Shared client for outbound calls (Open Food Facts, TheMealDB) with
    /// timeouts, so a slow upstream can't tie up request handlers.
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(config: Config, pool: PgPool) -> Result<Self, CryptoError> {
        let crypto = Crypto::new(
            &config.data_encryption_key,
            config.data_encryption_key_previous.as_deref(),
        )?;
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(15))
            .user_agent("PantryPulse/0.1 (self-hosted; +https://github.com/lazaraus-light/PantryPulse)")
            .build()
            .expect("HTTP client configuration is valid");
        Ok(Self {
            config,
            crypto,
            pool,
            http,
        })
    }
}
