use axum::{
    extract::{ws::WebSocketUpgrade, State},
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::collections::HashMap;
use tracing::{error, info, warn};

use crate::models::AppState;

pub async fn handle_websocket(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(socket: axum::extract::ws::WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();

    let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
    let mut last_prices: HashMap<String, f64> = HashMap::new();

    loop {
        tokio::select! {
            _ = interval.tick() => {
                let prices = state.cache.get_all_prices();
                let mut updates = Vec::new();

                for price in prices {
                    let should_send = last_prices
                        .get(&price.symbol)
                        .map(|&old_price| (old_price - price.price).abs() > 0.01)
                        .unwrap_or(true);

                    if should_send {
                        last_prices.insert(price.symbol.clone(), price.price);
                        updates.push(serde_json::json!({
                            "type": "price_update",
                            "data": price
                        }));
                    }
                }

                for update in updates {
                    if let Err(e) = sender.send(axum::extract::ws::Message::Text(update.to_string())).await {
                        warn!("Failed to send WebSocket message: {}", e);
                        break;
                    }
                }
            }
            msg = receiver.next() => {
                match msg {
                    Some(Ok(axum::extract::ws::Message::Close(_))) => {
                        info!("WebSocket connection closed");
                        break;
                    }
                    Some(Ok(axum::extract::ws::Message::Text(text))) => {
                        if let Ok(subscription) = serde_json::from_str::<serde_json::Value>(&text) {
                            if let Some(symbol) = subscription.get("symbol").and_then(|s| s.as_str()) {
                                let price = state.cache.get_price(symbol);
                                if let Some(price_data) = price {
                                    let response = serde_json::json!({
                                        "type": "price",
                                        "data": price_data
                                    });
                                    if let Err(e) = sender.send(axum::extract::ws::Message::Text(response.to_string())).await {
                                        error!("Failed to send price: {}", e);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(e)) => {
                        error!("WebSocket error: {}", e);
                        break;
                    }
                    None => break,
                    _ => {}
                }
            }
        }
    }
}

