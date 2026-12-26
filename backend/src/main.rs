mod config;
mod database;
mod errors;
mod handlers;
mod middleware;
mod models;
mod routes;
mod schemas;
mod services;

use axum::{routing::get, Router};
use config::Config;
use std::net::SocketAddr;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let config = Config::from_env();
    let app = Router::new()
        .route("/health", get(handlers::health))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let address = SocketAddr::from(([0, 0, 0, 0], config.server_port));
    println!("INVOA backend berjalan di http://{address}");
    let listener = tokio::net::TcpListener::bind(address).await.expect("gagal bind server");
    axum::serve(listener, app).await.expect("server berhenti");
}

