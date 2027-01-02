mod agent;
mod config;
mod database;
mod errors;
mod handlers;
mod middleware;
mod models;
mod purchase;
mod routes;
mod schemas;
mod services;
mod state;

use config::Config;
use invoa_agent_security::{assistant::Assistant, llm::ChatCompletions};
use std::{net::SocketAddr, sync::Arc};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let config = Config::from_env()?;
    let pool = database::pool(&config)?;
    if let Some(db) = &pool {
        sqlx::query("SELECT 1")
            .execute(db)
            .await
            .map_err(|_| "PostgreSQL tidak dapat dihubungi")?;
    } else {
        tracing::warn!("DATABASE_URL kosong, hanya health check lokal");
    }
    let verifier = config.verifier()?;
    let model = ChatCompletions::from_env()?;
    match &model {
        Some(model) => tracing::info!(?model, "LLM agent aktif"),
        None => tracing::warn!("AGENT_LLM_* kosong, agent hanya membaca kalimat pembelian lengkap"),
    }
    let agent = Arc::new(Assistant::new(model));
    let app = routes::router(
        config.origins,
        state::AppState {
            agent,
            pool,
            verifier,
        },
    );

    let address = SocketAddr::from(([0, 0, 0, 0], config.server_port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "INVOA backend berjalan");
    axum::serve(listener, app).await?;
    Ok(())
}
