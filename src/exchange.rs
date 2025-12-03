use crate::models::{AppState, PriceData};
use crate::config::Config;
use chrono::Utc;
use std::time::Duration;
use tracing::{error, info, warn};

pub async fn start_price_fetcher(state: std::sync::Arc<AppState>) {
    info!("Starting price fetcher background task");

    let config = Config::from_env();
    let mut interval = tokio::time::interval(Duration::from_secs(config.exchanges.fetch_interval_secs));
    interval.tick().await;

    let symbols = vec!["BTC", "ETH", "SOL", "BNB", "ADA", "DOT", "AVAX", "MATIC"];

    loop {
        interval.tick().await;

        for symbol in &symbols {
            let state = state.clone();
            let symbol = symbol.to_string();
            let config = config.clone();
            tokio::spawn(async move {
                if let Err(e) = fetch_and_update_prices_with_retry(&state, &symbol, &config).await {
                    warn!(symbol = %symbol, error = %e, "Failed to fetch prices after retries");
                }
            });
        }
    }
}

async fn fetch_and_update_prices_with_retry(
    state: &AppState,
    symbol: &str,
    config: &Config,
) -> anyhow::Result<()> {
    let mut last_error = None;

    for attempt in 1..=config.exchanges.retry_attempts {
        match fetch_and_update_prices(state, symbol, config).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_error = Some(e);
                if attempt < config.exchanges.retry_attempts {
                    tokio::time::sleep(Duration::from_secs(config.exchanges.retry_delay_secs)).await;
                }
            }
        }
    }

    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("Unknown error")))
}

async fn fetch_and_update_prices(
    state: &AppState,
    symbol: &str,
    config: &Config,
) -> anyhow::Result<()> {
    let usd_pair = format!("{}USD", symbol);
    let timeout = Duration::from_secs(config.exchanges.request_timeout_secs);

    let (binance_result, coinbase_result, kraken_result) = tokio::join!(
        tokio::time::timeout(timeout, fetch_binance_price(&usd_pair)),
        tokio::time::timeout(timeout, fetch_coinbase_price(symbol)),
        tokio::time::timeout(timeout, fetch_kraken_price(symbol)),
    );

    let now = Utc::now();

    if let Ok(Ok(price)) = binance_result {
        state.cache.update_price(PriceData {
            symbol: symbol.to_string(),
            price,
            exchange: "binance".to_string(),
            timestamp: now,
        });
    }

    if let Ok(Ok(price)) = coinbase_result {
        state.cache.update_price(PriceData {
            symbol: symbol.to_string(),
            price,
            exchange: "coinbase".to_string(),
            timestamp: now,
        });
    }

    if let Ok(Ok(price)) = kraken_result {
        state.cache.update_price(PriceData {
            symbol: symbol.to_string(),
            price,
            exchange: "kraken".to_string(),
            timestamp: now,
        });
    }

    Ok(())
}

async fn fetch_binance_price(pair: &str) -> anyhow::Result<f64> {
    let url = format!("https://api.binance.com/api/v3/ticker/price?symbol={}", pair);
    let response: serde_json::Value = reqwest::get(&url).await?.json().await?;

    response
        .get("price")
        .and_then(|p| p.as_str())
        .and_then(|p| p.parse::<f64>().ok())
        .ok_or_else(|| anyhow::anyhow!("Invalid Binance response"))
}

async fn fetch_coinbase_price(symbol: &str) -> anyhow::Result<f64> {
    let url = format!("https://api.coinbase.com/v2/exchange-rates?currency={}", symbol);
    let response: serde_json::Value = reqwest::get(&url).await?.json().await?;

    response
        .get("data")
        .and_then(|d| d.get("rates"))
        .and_then(|r| r.get("USD"))
        .and_then(|p| p.as_str())
        .and_then(|p| p.parse::<f64>().ok())
        .ok_or_else(|| anyhow::anyhow!("Invalid Coinbase response"))
}

async fn fetch_kraken_price(symbol: &str) -> anyhow::Result<f64> {
    let pair = format!("{}USD", symbol);
    let url = format!("https://api.kraken.com/0/public/Ticker?pair={}", pair);
    let response: serde_json::Value = reqwest::get(&url).await?.json().await?;

    let result = response
        .get("result")
        .ok_or_else(|| anyhow::anyhow!("No result in Kraken response"))?;

    let ticker_key = result
        .as_object()
        .and_then(|o| o.keys().next())
        .ok_or_else(|| anyhow::anyhow!("No ticker key in Kraken response"))?;

    result
        .get(ticker_key)
        .and_then(|t| t.get("c"))
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.get(0))
        .and_then(|p| p.as_str())
        .and_then(|p| p.parse::<f64>().ok())
        .ok_or_else(|| anyhow::anyhow!("Invalid Kraken response"))
}

