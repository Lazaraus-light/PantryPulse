mod api;
mod audit;
mod auth;
mod config;
mod content_digest;
mod crypto;
mod data_keys;
mod database;
mod erasure;
mod error;
mod health;
mod health_consent;
mod key_wrap;
mod ocr;
mod rate_limit;
mod state;
#[cfg(test)]
mod test_support;

use std::{net::SocketAddr, process::ExitCode};

use axum::{
    extract::DefaultBodyLimit,
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderName, HeaderValue, Method,
    },
};
use tokio::net::TcpListener;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::{config::Config, database::connect, state::AppState};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Not `Debug`, which would hide the instructions in the message.
            eprintln!("ERROR: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "pantrypulse_backend=debug,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;
    let pool = connect(&config).await?;

    if config.run_migrations {
        sqlx::migrate!("./migrations").run(&pool).await?;
    }

    let addr: SocketAddr = format!("{}:{}", config.backend_host, config.backend_port).parse()?;
    let state = AppState::new(config, pool)?;
    data_keys::prepare(&state.crypto, &state.pool).await?;

    // `pantrypulse-backend purge-health-data` removes health data whose 48-hour
    // grace period after consent withdrawal has ended, then exits. The server
    // also does this every 15 minutes on its own.
    if std::env::args().nth(1).as_deref() == Some("purge-health-data") {
        let purged = health_consent::purge_due(&state).await.map_err(|error| error.message)?;
        println!("Removed health data for {purged} user(s) whose grace period had ended.");
        return Ok(());
    }

    // Before any request: a restored backup may contain deleted accounts.
    erasure::warn_if_not_recorded(&state);
    erasure::enforce(&state).await.map_err(|error| error.message)?;

    // `pantrypulse-backend purge-erased-users` removes what is left of accounts
    // deleted more than 48 hours ago, then exits. The server also does this
    // every 30 days on its own.
    if std::env::args().nth(1).as_deref() == Some("purge-erased-users") {
        return purge_erased_users(&state).await;
    }

    let cors = cors_layer(&state.config)?;
    rate_limit::spawn_rate_limit_cleanup(state.clone());
    health_consent::spawn_health_data_purge(state.clone());
    data_keys::spawn_key_refresh(state.clone());
    erasure::spawn_erasure_jobs(state.clone());
    auth::spawn_revoked_token_cleanup(state.clone());

    let app = api::router()
        .layer(DefaultBodyLimit::max(state.config.max_request_body_bytes))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state);

    tracing::info!("PantryPulse backend listening on {addr}");
    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn purge_erased_users(state: &AppState) -> Result<(), Box<dyn std::error::Error>> {
    erasure::scrub_audit_log(state).await.map_err(|error| error.message)?;
    match erasure::purge_erased_users(state, false).await.map_err(|error| error.message)? {
        erasure::PurgeOutcome::Done { removed, unexplained } => {
            println!("Removed the remaining data of {removed} deleted account(s).");
            if !unexplained.is_empty() {
                println!(
                    "Kept {} account(s) that have no key but were not deleted by their owners. \
                     Restore their keys from a backup:",
                    unexplained.len()
                );
                for user_id in unexplained {
                    println!("  {user_id}");
                }
            }
            Ok(())
        }
        _ => Err("some accounts have no key yet because an upgrade hasn't finished; nothing was removed".into()),
    }
}

fn cors_layer(config: &Config) -> Result<CorsLayer, Box<dyn std::error::Error>> {
    let mut cors = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            AUTHORIZATION,
            CONTENT_TYPE,
            HeaderName::from_static(content_digest::CONTENT_DIGEST),
        ]);

    let origins = config
        .cors_allowed_origins
        .iter()
        .map(|origin| origin.parse::<HeaderValue>())
        .collect::<Result<Vec<_>, _>>()?;

    if !origins.is_empty() {
        cors = cors.allow_origin(AllowOrigin::list(origins));
    }

    Ok(cors)
}
