use axum::{http::StatusCode, response::Json, routing::get, Router};
use std::sync::Arc;
use tracing::info;
use tokio::signal;

mod config;
mod error;
mod exchange;
mod handlers;
mod models;
mod routes;
mod websocket;

use models::AppState;
use config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            std::env::var("RUST_LOG")
                .unwrap_or_else(|_| "crypto_price_aggregator=info,tower_http=info".to_string()),
        )
        .init();

    dotenv::dotenv().ok();

    let config = Config::from_env();
    let app_state = Arc::new(AppState::new());

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/ready", get(ready_check))
        .nest("/api/v1", routes::create_router())
        .route("/ws", axum::routing::get(websocket::handle_websocket))
        .layer(crate::middleware::rate_limit_layer_with_config(config.server.clone()))
        .layer(axum::middleware::from_fn(crate::middleware::logging_middleware))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(
            tower_http::cors::CorsLayer::new()
                .allow_origin(tower_http::cors::Any)
                .allow_methods(tower_http::cors::Any)
                .allow_headers(tower_http::cors::Any),
        )
        .with_state(app_state.clone());

    let port = config.server.port;

    tokio::spawn(exchange::start_price_fetcher(app_state.clone()));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port))
        .await
        .map_err(|e| anyhow::anyhow!("Failed to bind to port {}: {}", port, e))?;

    info!("Server running on http://0.0.0.0:{}", port);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| anyhow::anyhow!("Server error: {}", e))?;

    info!("Server shutdown complete");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, shutting down gracefully...");
        },
        _ = terminate => {
            info!("Received terminate signal, shutting down gracefully...");
        },
    }
}

async fn health_check() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "healthy",
            "service": "crypto-price-aggregator",
            "timestamp": chrono::Utc::now().to_rfc3339()
        })),
    )
}

async fn ready_check(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
) -> (StatusCode, Json<serde_json::Value>) {
    let has_prices = !state.cache.get_all_prices().is_empty();

    if has_prices {
        (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "ready",
                "prices_available": true,
                "service": "crypto-price-aggregator"
            })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "prices_available": false,
                "service": "crypto-price-aggregator"
            })),
        )
    }
}

mod middleware {
    use axum::{extract::Request, middleware::Next, response::Response};
    use std::time::Instant;
    use tower_governor::{governor::GovernorConfigBuilder, GovernorLayer};
    use crate::config::ServerConfig;

    pub fn rate_limit_layer_with_config(server_config: ServerConfig) -> GovernorLayer {
        let config = Box::pin(
            GovernorConfigBuilder::default()
                .per_second(server_config.rate_limit_per_second)
                .burst_size(server_config.rate_limit_burst)
                .finish()
                .unwrap(),
        );
        GovernorLayer::new(config)
    }

    pub async fn logging_middleware(request: Request, next: Next) -> Response {
        let start = Instant::now();
        let method = request.method().clone();
        let uri = request.uri().clone();

        let response = next.run(request).await;

        let duration = start.elapsed();
        let status = response.status();

        tracing::info!(
            method = %method,
            uri = %uri,
            status = %status.as_u16(),
            duration_ms = duration.as_millis(),
            "Request processed"
        );

        response
    }
}
