# Crypto Price Aggregator

Real-time cryptocurrency price aggregation service with WebSocket support, built with Rust and Axum.

## Features

- Multi-exchange price aggregation (Binance, Coinbase, Kraken)
- Real-time WebSocket price updates
- Price alerts system
- REST API for price queries
- In-memory caching with automatic updates
- Rate limiting and structured logging

## Tech Stack

- Axum 0.7, Tokio, WebSocket support
- Multi-exchange API integration
- Background job processing
- DashMap for concurrent caching

## Setup

1. Set up `.env` with `PORT` (optional)
2. Start server: `cargo run`

## API Endpoints

- `GET /health` - Health check
- `GET /ready` - Readiness check
- `GET /api/v1/prices` - Get all aggregated prices
- `GET /api/v1/prices/:symbol` - Get price for symbol
- `GET /api/v1/symbols` - Get available symbols
- `GET /api/v1/alerts` - Get all alerts
- `POST /api/v1/alerts` - Create price alert
- `GET /api/v1/alerts/:alert_id` - Get alert
- `DELETE /api/v1/alerts/:alert_id` - Delete alert
- `WS /ws` - WebSocket for real-time price updates
