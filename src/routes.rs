use axum::Router;
use crate::handlers;
use crate::AppState;
use std::sync::Arc;

pub fn create_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/prices", axum::routing::get(handlers::get_all_prices))
        .route("/prices/:symbol", axum::routing::get(handlers::get_price))
        .route("/symbols", axum::routing::get(handlers::get_symbols))
        .route("/alerts", axum::routing::get(handlers::get_alerts).post(handlers::create_alert))
        .route("/alerts/:alert_id", axum::routing::get(handlers::get_alert).delete(handlers::delete_alert))
}

