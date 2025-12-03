use axum::{http::StatusCode, response::Json};
use serde_json::json;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Exchange API error: {0}")]
    ExchangeApi(String),

    #[error("Price not found for symbol: {0}")]
    PriceNotFound(String),

    #[error("Invalid symbol: {0}")]
    InvalidSymbol(String),

    #[error("Alert not found: {0}")]
    AlertNotFound(uuid::Uuid),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            AppError::PriceNotFound(_) | AppError::AlertNotFound(_) => StatusCode::NOT_FOUND,
            AppError::InvalidSymbol(_) => StatusCode::BAD_REQUEST,
            AppError::ExchangeApi(_) | AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn to_json(&self) -> Json<serde_json::Value> {
        Json(json!({
            "error": self.to_string()
        }))
    }
}

