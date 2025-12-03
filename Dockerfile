FROM rust:1.75 as builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && \
    apt-get install -y ca-certificates && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/crypto-price-aggregator /usr/local/bin/crypto-price-aggregator

ENV PORT=3000
ENV RUST_LOG=info

EXPOSE 3000

CMD ["crypto-price-aggregator"]

