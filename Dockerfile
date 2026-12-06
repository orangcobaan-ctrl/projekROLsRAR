# tahap 1: build aset frontend
FROM node:22-bookworm-slim AS frontend-builder
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY resources/ resources/
COPY tsconfig.json vite.config.ts ./
RUN npm run build

# tahap 2: build biner Rust mode release
FROM rust:1.100-bookworm AS rust-builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock build.rs ./
COPY .cargo/ .cargo/
COPY crates/ crates/
COPY src/ src/
COPY database/ database/
RUN cargo build --release

# tahap 3: image produksi minimal
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
COPY --from=rust-builder /app/target/release/arsipku /app/arsipku
COPY --from=frontend-builder /app/public /app/public
COPY resources/views /app/resources/views
RUN mkdir -p /app/storage/app /app/storage/logs

ENV SERVER_HOST=0.0.0.0
ENV SERVER_MAX_CONNECTIONS=2048
EXPOSE 8000

CMD ["sh", "-c", "export SERVER_PORT=${PORT:-8000} && ./arsipku migrate --force && exec ./arsipku"]
