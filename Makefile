ROOT_MANIFEST := Cargo.toml
REDIRECT_MANIFEST := redirect/Cargo.toml
UI_DIR := ui/dashboard
COMPOSE := docker compose -f redirect/docker-compose.yml

# Crates in the redirect workspace; everything else lives in the root workspace
# (api, workers/*, redirect/shortas-common).
REDIRECT_PKGS := click-router click-router-api click-tracker click-aggregator click-aggregator-api conversion-attributor shortas-stream

# Manifest that owns package $(1)
manifest_for = $(if $(filter $(1),$(REDIRECT_PKGS)),$(REDIRECT_MANIFEST),$(ROOT_MANIFEST))

# Run `cargo $(1)` against both workspaces
define both
	cargo $(1) --manifest-path $(ROOT_MANIFEST) $(2)
	cargo $(1) --manifest-path $(REDIRECT_MANIFEST) $(2)
endef

# ── Build ─────────────────────────────────────────────────

.PHONY: build build-rust build-ui
build: build-rust

build-rust:
	$(call both,build,--workspace)

build-ui:
	npm --prefix $(UI_DIR) install
	npm --prefix $(UI_DIR) run build

build-%:
	cargo build --manifest-path $(call manifest_for,$*) -p $*

# ── Release ───────────────────────────────────────────────

.PHONY: release
release:
	$(call both,build,--release --workspace)

release-%:
	cargo build --release --manifest-path $(call manifest_for,$*) -p $*

# ── Test ──────────────────────────────────────────────────

.PHONY: test test-rust test-ui
test: test-rust

test-rust:
	$(call both,test,--workspace)

test-ui:
	npm --prefix $(UI_DIR) test

test-%:
	cargo test --manifest-path $(call manifest_for,$*) -p $*

# ── Lint / Check ──────────────────────────────────────────

.PHONY: check clippy fmt
check:
	$(call both,check,--workspace)

clippy:
	$(call both,clippy,--workspace -- -D warnings)

fmt:
	$(call both,fmt,--all)

# ── Bench ─────────────────────────────────────────────────

.PHONY: bench
bench:
	$(call both,bench,--workspace)

bench-%:
	cargo bench --manifest-path $(call manifest_for,$*) -p $*

# ── Geolocation databases ─────────────────────────────────

# Pinned in the Dockerfiles of the two services. GEOIP_PREFIX is where to take
# them from: our copies, or OpenGeoIP's own images for a version not copied yet.
GEOIP_PREFIX ?= ghcr.io/shortas-tech/shortas/opengeoip-
GEOIP_UPSTREAM := ghcr.io/opengeoip/databases/
GEOIP_DIR := redirect/data/geo-ip
geoip_version = $(shell sed -n 's/^ARG GEOIP_VERSION=//p' redirect/$(1)/Dockerfile)
GEOIP_CITY = city:$(call geoip_version,click-tracker)
GEOIP_COUNTRY = country:$(call geoip_version,click-router)

.PHONY: geo-check geo-data geo-mirror
geo-check:
	@city='$(GEOIP_CITY)'; country='$(GEOIP_COUNTRY)'; \
	city=$${city#*:}; country=$${country#*:}; \
	test -n "$${city%%@*}" && test "$${city%%@*}" = "$${country%%@*}" || \
		{ echo "The router and the tracker must pin the same GEOIP_VERSION: $$country, $$city"; exit 1; }

# Downloads both databases, to run the services from source
geo-data: geo-check
	@set -e; for image in $(GEOIP_CITY) $(GEOIP_COUNTRY); do \
		file=opengeoip-$${image%%:*}.mmdb; \
		id=$$(docker create $(GEOIP_PREFIX)$$image none); \
		docker cp -q $$id:/$$file $(GEOIP_DIR)/$$file || { docker rm $$id >/dev/null; exit 1; }; \
		docker rm $$id >/dev/null; \
		echo "$(GEOIP_DIR)/$$file"; \
	done

# Copies the pinned images to our registry. This publishes them.
geo-mirror: geo-check
	@set -e; for image in $(GEOIP_CITY) $(GEOIP_COUNTRY); do \
		docker buildx imagetools create -t $(GEOIP_PREFIX)$${image%%@*} $(GEOIP_UPSTREAM)$$image; \
	done

# ── Docker ────────────────────────────────────────────────

.PHONY: up down logs ps
up:
	$(COMPOSE) up -d

down:
	$(COMPOSE) down

logs:
	$(COMPOSE) logs -f

ps:
	$(COMPOSE) ps

# ── AWS emulators ─────────────────────────────────────────

AWS_COMPOSE := docker compose -f infra/custom/docker-compose.aws.yml

.PHONY: aws-up aws-down
aws-up:
	$(AWS_COMPOSE) up -d --wait dynamodb kinesis opensearch redis rabbitmq
	$(AWS_COMPOSE) cp redis:/tls/ca.crt infra/custom/aws-local-ca.crt

aws-down:
	$(AWS_COMPOSE) down -v

# ── Clean ─────────────────────────────────────────────────

.PHONY: clean
clean:
	$(call both,clean,)
