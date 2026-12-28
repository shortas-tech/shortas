# Multi-stage build for click-tracker
ARG RUST_VERSION=1.100
ARG DEBIAN_VERSION=trixie

# The geolocation database, from our copy of OpenGeoIP's image. OpenGeoIP
# deletes old versions, so a new one is copied first: see "Geolocation
# databases" in docs/develop/contributing.md.
ARG GEOIP_PREFIX=ghcr.io/shortas-tech/shortas/opengeoip-
ARG GEOIP_VERSION=2026.12.23@sha256:722fd8b2617db251e038171f0b3206ab39066d9314c37369756f6233761907a8

FROM ${GEOIP_PREFIX}city:${GEOIP_VERSION} AS geoip

FROM rust:${RUST_VERSION}-slim as builder

# Install system dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    g++ \
    make \
    cmake \
    && rm -rf /var/lib/apt/lists/*

# Set working directory
WORKDIR /app

# Copy workspace manifests from redirect repo
COPY redirect/Cargo.toml redirect/Cargo.lock ./redirect/

# Copy all workspace members (needed for workspace resolution)
COPY redirect/click-router/ ./redirect/click-router/
COPY redirect/click-router-api/ ./redirect/click-router-api/
COPY redirect/click-tracker/ ./redirect/click-tracker/
COPY redirect/click-aggregator/ ./redirect/click-aggregator/
COPY redirect/click-aggregator-api/ ./redirect/click-aggregator-api/
COPY redirect/conversion-attributor/ ./redirect/conversion-attributor/
COPY redirect/shortas-common/ ./redirect/shortas-common/
COPY redirect/shortas-stream/ ./redirect/shortas-stream/


# Copy data files (geo-ip, ua-parser)
COPY redirect/data/ ./redirect/data/

# Build the application from the redirect workspace
WORKDIR /app/redirect
RUN cargo build --release -p click-tracker

# Runtime stage
FROM debian:${DEBIAN_VERSION}-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -r -s /bin/false shortas

# Set working directory
WORKDIR /app

# Copy binary, config, and data from builder
COPY --from=builder /app/redirect/target/release/click-tracker /app/
COPY --from=builder /app/redirect/click-tracker/config/ ./config/
COPY --from=builder /app/redirect/data/ ./data/

# Change ownership
RUN chown -R shortas:shortas /app

# After the chown, which would store a second copy of the file
COPY --from=geoip --chown=shortas:shortas /opengeoip-city.mmdb ./data/geo-ip/

# Switch to non-root user
USER shortas

# Run the application
CMD ["./click-tracker", "-r", "production"]
