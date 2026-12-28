# syntax=docker/dockerfile:1.4

# ==============================================================================
# Click Router - High-performance redirect service
# ==============================================================================

ARG RUST_VERSION=1.100
ARG DEBIAN_VERSION=trixie

# The geolocation database, from our copy of OpenGeoIP's image. OpenGeoIP
# deletes old versions, so a new one is copied first: see "Geolocation
# databases" in docs/develop/contributing.md.
ARG GEOIP_PREFIX=ghcr.io/shortas-tech/shortas/opengeoip-
ARG GEOIP_VERSION=2026.12.23@sha256:9d9c7eb14395600754b13474f811cbe3366d2fc78a3079d81cabac2c144cec2d

FROM ${GEOIP_PREFIX}country:${GEOIP_VERSION} AS geoip

# ------------------------------------------------------------------------------
# Stage 1: Builder - Compile application
# ------------------------------------------------------------------------------
FROM rust:${RUST_VERSION}-slim AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    ca-certificates \
    g++ \
    make \
    cmake \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy workspace structure
COPY redirect/Cargo.toml redirect/Cargo.lock ./redirect/
COPY redirect/click-router/ ./redirect/click-router/
COPY redirect/click-router-api/ ./redirect/click-router-api/
COPY redirect/click-tracker/ ./redirect/click-tracker/
COPY redirect/click-aggregator/ ./redirect/click-aggregator/
COPY redirect/click-aggregator-api/ ./redirect/click-aggregator-api/
COPY redirect/conversion-attributor/ ./redirect/conversion-attributor/
COPY redirect/shortas-common/ ./redirect/shortas-common/
COPY redirect/shortas-stream/ ./redirect/shortas-stream/
COPY redirect/data/ ./redirect/data/

# Build application
WORKDIR /app/redirect
RUN cargo build --release -p click-router

# ------------------------------------------------------------------------------
# Stage 2: Runtime - Minimal production image
# ------------------------------------------------------------------------------
FROM debian:${DEBIAN_VERSION}-slim AS runtime

LABEL org.opencontainers.image.title="Click Router" \
      org.opencontainers.image.description="High-performance redirect and routing service" \
      org.opencontainers.image.vendor="Shortas" \
      org.opencontainers.image.source="https://github.com/shortas-tech/shortas"

# Install runtime dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home --shell /usr/sbin/nologin shortas

WORKDIR /app

# Copy artifacts from builder
COPY --from=builder --chown=shortas:shortas /app/redirect/target/release/click-router ./
COPY --from=builder --chown=shortas:shortas /app/redirect/click-router/config/ ./config/
COPY --from=builder --chown=shortas:shortas /app/redirect/data/ ./data/
COPY --from=geoip --chown=shortas:shortas /opengeoip-country.mmdb ./data/geo-ip/

USER shortas

EXPOSE 5800 4433

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -sf "http://localhost:$(echo ${APP_METRICS_ADDR:-0.0.0.0:9090} | cut -d: -f2)/health" || exit 1

ENTRYPOINT ["./click-router"]
CMD ["-r", "production"]
