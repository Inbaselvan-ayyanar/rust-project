# ── Stage 1: cargo-chef planner ───────────────────────────────────────────────
# cargo-chef computes the minimal set of files needed to build dependencies.
# This layer only changes when Cargo.toml or Cargo.lock changes.
FROM rust:latest AS chef

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    libpq-dev \
    cmake \
    g++ \
    && rm -rf /var/lib/apt/lists/*

RUN cargo install cargo-chef --locked

WORKDIR /app

# ── Stage 2: Planner ──────────────────────────────────────────────────────────
# Analyses Cargo.toml and produces a recipe.json that describes
# exactly which dependencies need to be compiled.
FROM chef AS planner

COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ── Stage 3: Cacher ───────────────────────────────────────────────────────────
# Compiles ONLY the dependencies using the recipe.
# This layer is cached by Docker and only re-runs when
# Cargo.toml or Cargo.lock changes — not when src/ changes.
FROM chef AS cacher

COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

# ── Stage 4: Builder ──────────────────────────────────────────────────────────
# Compiles only the application code.
# Dependencies are already compiled in the cacher stage.
# This is the only stage that re-runs on src/ changes — takes ~30 seconds.
FROM chef AS builder

# Copy pre-compiled dependencies from cacher
COPY --from=cacher /app/target target
COPY --from=cacher /usr/local/cargo /usr/local/cargo

# Copy real source code
COPY . .

# Build both binaries — dependencies already compiled, only app code compiles
RUN cargo build --release --bin proj1
RUN cargo build --release --bin download_model

# ── Download model during build ───────────────────────────────────────────────
# Runs download_model to fetch sentence-transformers/all-MiniLM-L6-v2
# and cache it in the image so the container starts without downloading.
RUN mkdir -p /app/.model_cache && \
    EMBEDDING_MODEL=sentence-transformers/all-MiniLM-L6-v2 \
    MODEL_CACHE_DIR=/app/.model_cache \
    ./target/release/download_model

# ── Stage 5: Runtime ──────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y \
    libssl3 \
    libpq5 \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/proj1 ./proj1
COPY --from=builder /app/migrations ./migrations
COPY --from=builder /app/.model_cache ./.model_cache

EXPOSE 8080

CMD ["./proj1"]
