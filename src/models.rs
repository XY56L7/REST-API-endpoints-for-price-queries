use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use dashmap::DashMap;
use parking_lot::RwLock;

#[derive(Clone)]
pub struct AppState {
    pub cache: Arc<PriceCache>,
    pub alerts: Arc<AlertManager>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(PriceCache::new()),
            alerts: Arc::new(AlertManager::new()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceData {
    pub symbol: String,
    pub price: f64,
    pub exchange: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedPrice {
    pub symbol: String,
    pub price: f64,
    pub exchanges: Vec<ExchangePrice>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangePrice {
    pub exchange: String,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceAlert {
    pub id: uuid::Uuid,
    pub symbol: String,
    pub target_price: f64,
    pub direction: AlertDirection,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AlertDirection {
    Above,
    Below,
}

#[derive(Debug, Deserialize)]
pub struct CreateAlertRequest {
    pub symbol: String,
    pub target_price: f64,
    pub direction: AlertDirection,
}

pub struct PriceCache {
    prices: DashMap<String, AggregatedPrice>,
    exchange_prices: DashMap<String, Vec<PriceData>>,
}

impl PriceCache {
    pub fn new() -> Self {
        Self {
            prices: DashMap::new(),
            exchange_prices: DashMap::new(),
        }
    }

    pub fn update_price(&self, price: PriceData) {
        self.exchange_prices
            .entry(price.symbol.clone())
            .and_modify(|prices| {
                if let Some(existing) = prices.iter_mut().find(|p| p.exchange == price.exchange) {
                    *existing = price.clone();
                } else {
                    prices.push(price.clone());
                }
            })
            .or_insert_with(|| vec![price.clone()]);

        let symbol_prices: Vec<_> = self
            .exchange_prices
            .get(&price.symbol)
            .map(|p| p.value().clone())
            .unwrap_or_default();

        if symbol_prices.is_empty() {
            return;
        }

        let valid_prices: Vec<_> = symbol_prices
            .iter()
            .filter(|p| {
                let age = Utc::now().signed_duration_since(p.timestamp);
                age.num_seconds() < 120
            })
            .collect();

        if valid_prices.is_empty() {
            return;
        }

        let avg_price = valid_prices.iter().map(|p| p.price).sum::<f64>() / valid_prices.len() as f64;

        let exchanges: Vec<ExchangePrice> = valid_prices
            .iter()
            .map(|p| ExchangePrice {
                exchange: p.exchange.clone(),
                price: p.price,
            })
            .collect();

        let aggregated = AggregatedPrice {
            symbol: price.symbol.clone(),
            price: avg_price,
            exchanges,
            timestamp: Utc::now(),
        };

        self.prices.insert(price.symbol, aggregated);
    }

    pub fn get_price(&self, symbol: &str) -> Option<AggregatedPrice> {
        self.prices.get(symbol).map(|p| p.value().clone())
    }

    pub fn get_all_prices(&self) -> Vec<AggregatedPrice> {
        self.prices.iter().map(|p| p.value().clone()).collect()
    }

    pub fn get_symbols(&self) -> Vec<String> {
        self.prices.iter().map(|p| p.key().clone()).collect()
    }
}

pub struct AlertManager {
    alerts: Arc<RwLock<HashMap<uuid::Uuid, PriceAlert>>>,
    symbol_alerts: Arc<RwLock<HashMap<String, Vec<uuid::Uuid>>>>,
}

impl AlertManager {
    pub fn new() -> Self {
        Self {
            alerts: Arc::new(RwLock::new(HashMap::new())),
            symbol_alerts: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn add_alert(&self, alert: PriceAlert) {
        let id = alert.id;
        let symbol = alert.symbol.clone();

        self.alerts.write().insert(id, alert);
        self.symbol_alerts
            .write()
            .entry(symbol)
            .or_insert_with(Vec::new)
            .push(id);
    }

    pub fn remove_alert(&self, id: &uuid::Uuid) -> Option<PriceAlert> {
        if let Some(alert) = self.alerts.write().remove(id) {
            if let Some(ids) = self.symbol_alerts.write().get_mut(&alert.symbol) {
                ids.retain(|&x| x != *id);
            }
            Some(alert)
        } else {
            None
        }
    }

    pub fn get_alerts_for_symbol(&self, symbol: &str) -> Vec<PriceAlert> {
        let alert_ids = self
            .symbol_alerts
            .read()
            .get(symbol)
            .cloned()
            .unwrap_or_default();

        alert_ids
            .iter()
            .filter_map(|id| self.alerts.read().get(id).cloned())
            .collect()
    }

    pub fn get_all_alerts(&self) -> Vec<PriceAlert> {
        self.alerts.read().values().cloned().collect()
    }

    pub fn get_alert(&self, id: &uuid::Uuid) -> Option<PriceAlert> {
        self.alerts.read().get(id).cloned()
    }

    pub fn has_alert(&self, id: &uuid::Uuid) -> bool {
        self.alerts.read().contains_key(id)
    }

    pub fn check_alerts(&self, symbol: &str, current_price: f64) -> Vec<PriceAlert> {
        let alerts = self.get_alerts_for_symbol(symbol);
        alerts
            .into_iter()
            .filter(|alert| {
                match alert.direction {
                    AlertDirection::Above => current_price >= alert.target_price,
                    AlertDirection::Below => current_price <= alert.target_price,
                }
            })
            .collect()
    }
}

