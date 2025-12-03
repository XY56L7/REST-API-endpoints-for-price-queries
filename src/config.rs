use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub exchanges: ExchangeConfig,
    pub cache: CacheConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub port: u16,
    pub rate_limit_per_second: u32,
    pub rate_limit_burst: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeConfig {
    pub fetch_interval_secs: u64,
    pub request_timeout_secs: u64,
    pub retry_attempts: u32,
    pub retry_delay_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub price_ttl_secs: u64,
    pub max_exchange_prices_per_symbol: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                port: 3000,
                rate_limit_per_second: 20,
                rate_limit_burst: 50,
            },
            exchanges: ExchangeConfig {
                fetch_interval_secs: 5,
                request_timeout_secs: 10,
                retry_attempts: 3,
                retry_delay_secs: 1,
            },
            cache: CacheConfig {
                price_ttl_secs: 60,
                max_exchange_prices_per_symbol: 10,
            },
        }
    }
}

impl Config {
    pub fn from_env() -> Self {
        let mut config = Self::default();

        if let Ok(port) = std::env::var("PORT") {
            if let Ok(p) = port.parse() {
                config.server.port = p;
            }
        }

        config
    }
}

