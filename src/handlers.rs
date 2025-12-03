use axum::{extract::Path, http::StatusCode, response::Json, extract::State};
use chrono::Utc;
use uuid::Uuid;

use crate::models::*;
use crate::AppState;
use std::sync::Arc;

pub async fn get_price(
    State(state): State<Arc<AppState>>,
    Path(symbol): Path<String>,
) -> std::result::Result<Json<AggregatedPrice>, (StatusCode, Json<serde_json::Value>)> {
    let price = state.cache.get_price(&symbol.to_uppercase());

    match price {
        Some(p) => Ok(Json(p)),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "Price not found for symbol"
            })),
        )),
    }
}

pub async fn get_all_prices(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let prices = state.cache.get_all_prices();
    Json(serde_json::json!({
        "prices": prices,
        "count": prices.len()
    }))
}

pub async fn get_symbols(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let symbols = state.cache.get_symbols();
    Json(serde_json::json!({
        "symbols": symbols,
        "count": symbols.len()
    }))
}

pub async fn create_alert(
    State(state): State<Arc<AppState>>,
    axum::Json(payload): axum::Json<CreateAlertRequest>,
) -> std::result::Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let symbol = payload.symbol.to_uppercase();

    let current_price = state.cache.get_price(&symbol);

    if current_price.is_none() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Symbol not available"
            })),
        ));
    }

    let alert = PriceAlert {
        id: Uuid::new_v4(),
        symbol: symbol.clone(),
        target_price: payload.target_price,
        direction: payload.direction,
        created_at: Utc::now(),
    };

    state.alerts.add_alert(alert.clone());

    tokio::spawn({
        let state = state.clone();
        let alert_id = alert.id;
        let symbol = symbol.clone();
        async move {
            check_alert_loop(state, alert_id, symbol).await;
        }
    });

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "alert_id": alert.id,
            "symbol": alert.symbol,
            "target_price": alert.target_price,
            "direction": format!("{:?}", alert.direction)
        })),
    ))
}

async fn check_alert_loop(state: Arc<AppState>, alert_id: Uuid, symbol: String) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));

    loop {
        interval.tick().await;

        if !state.alerts.has_alert(&alert_id) {
            break;
        }

        if let Some(price_data) = state.cache.get_price(&symbol) {
            let triggered = state.alerts.check_alerts(&symbol, price_data.price);

            if triggered.iter().any(|a| a.id == alert_id) {
                tracing::info!(
                    alert_id = %alert_id,
                    symbol = %symbol,
                    price = price_data.price,
                    "Price alert triggered"
                );
                state.alerts.remove_alert(&alert_id);
                break;
            }
        }
    }
}

pub async fn get_alert(
    State(state): State<Arc<AppState>>,
    Path(alert_id): Path<Uuid>,
) -> std::result::Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let alert = state.alerts.get_alert(&alert_id);

    match alert {
        Some(a) => Ok(Json(serde_json::json!({
            "alert_id": a.id,
            "symbol": a.symbol,
            "target_price": a.target_price,
            "direction": format!("{:?}", a.direction),
            "created_at": a.created_at
        }))),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "Alert not found"
            })),
        )),
    }
}

pub async fn delete_alert(
    State(state): State<Arc<AppState>>,
    Path(alert_id): Path<Uuid>,
) -> std::result::Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let removed = state.alerts.remove_alert(&alert_id);

    match removed {
        Some(_) => Ok((
            StatusCode::OK,
            Json(serde_json::json!({
                "message": "Alert deleted"
            })),
        )),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "Alert not found"
            })),
        )),
    }
}

pub async fn get_alerts(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let alerts = state.alerts.get_all_alerts();
    Json(serde_json::json!({
        "alerts": alerts,
        "count": alerts.len()
    }))
}

