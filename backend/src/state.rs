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
}

impl AppState {
    pub fn new(config: Config, pool: PgPool) -> Result<Self, CryptoError> {
        let crypto = Crypto::from_base64_key(&config.data_encryption_key)?;
        Ok(Self {
            config,
            crypto,
            pool,
        })
    }
}
