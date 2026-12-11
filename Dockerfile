# Build the React production bundle.
FROM node:22-bookworm-slim AS frontend-build
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# Compile the API and one-shot database utilities.
FROM rust:1-bookworm AS backend-build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY backend/ ./backend/
RUN cargo build --locked --release --manifest-path backend/Cargo.toml --bins

# Small runtime image: API + static frontend + migration/bootstrap binaries.
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libgcc-s1 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
RUN mkdir -p /app/uploads && chown -R 10001:10001 /app/uploads
COPY --from=backend-build /src/target/release/arttechpos-api /app/bin/arttechpos-api
COPY --from=backend-build /src/target/release/migrate /app/bin/migrate
COPY --from=backend-build /src/target/release/bootstrap_manager /app/bin/bootstrap_manager
COPY --from=frontend-build /src/frontend/dist/ /app/web/
ENV APP_HOST=0.0.0.0 \
    APP_PORT=8080 \
    APP_WEB_DIR=/app/web \
    RUST_LOG=arttechpos_api=info,tower_http=info
EXPOSE 8080
USER 10001:10001
ENTRYPOINT ["/app/bin/arttechpos-api"]
