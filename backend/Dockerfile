FROM rust:1-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY migrations ./migrations
COPY registries ./registries
RUN cargo build --release -p smtpilot-api

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    dnsutils \
    curl \
    openssl \
    certbot \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
RUN mkdir -p /app/storage/media /var/www/certbot
COPY --from=builder /app/target/release/smtpilot-api /usr/local/bin/smtpilot-api
COPY registries ./registries
ENV HTTP_HOST=0.0.0.0
ENV HTTP_PORT=8080
EXPOSE 8080
CMD ["smtpilot-api"]
