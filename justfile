set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

sccache := if `command -v sccache || true` == "" { "" } else { "sccache" }

default:
    @just --list

setup:
    git config core.hooksPath .githooks
    pnpm -C apps/web install --frozen-lockfile

dev:
    #!/usr/bin/env bash
    set -euo pipefail
    export MUKKE_DATA_DIR=dev-data/data
    export MUKKE_MUSIC_DIR=dev-data/music
    export MUKKE_COOKIE_SECURE=false
    export MUKKE_METRICS_BIND=127.0.0.1:4748
    export MUKKE_YTDLP_AUTO_UPDATE=false
    uv sync --project tools/ytm-search --frozen
    export PATH="$PWD/tools/ytm-search/.venv/bin:$PWD/tools/ytm-search:$PATH"
    pnpm -C apps/web install --frozen-lockfile
    cargo run -q -p mukke-server -- dev-seed
    cargo run -q -p mukke-server -- serve &
    server=$!
    trap 'kill $server 2>/dev/null || true' EXIT
    pnpm -C apps/web build:wasm
    pnpm -C apps/web dev

monitoring:
    docker compose -f docker/monitoring/compose.yml up -d --wait
    @echo "Grafana: http://localhost:3001"

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

deny:
    cargo deny check

lint:
    RUSTC_WRAPPER="{{sccache}}" cargo clippy --workspace --all-targets -- -D warnings

test:
    RUSTC_WRAPPER="{{sccache}}" cargo nextest run --workspace

[private]
sqlx-database:
    rm -f target/sqlx.db
    DATABASE_URL=sqlite:target/sqlx.db sqlx database create
    DATABASE_URL=sqlite:target/sqlx.db sqlx migrate run --source crates/mukke-server/migrations

sqlx-prepare: sqlx-database
    DATABASE_URL=sqlite:target/sqlx.db cargo sqlx prepare --workspace -- --all-targets || { git checkout -- .sqlx; exit 1; }

sqlx-check: sqlx-database
    DATABASE_URL=sqlite:target/sqlx.db cargo sqlx prepare --check --workspace -- --all-targets

web:
    pnpm -C apps/web build:wasm
    pnpm -C apps/web gen:api
    pnpm -C apps/web lint
    pnpm -C apps/web typecheck
    pnpm -C apps/web test
    pnpm -C apps/web build

android:
    cd apps/android && ./gradlew :app:testDebugUnitTest :app:lintDebug :app:assembleRelease

desktop:
    cd apps/desktop && cargo fmt --all -- --check && cargo deny check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo build --release

toolchain:
    @want=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml); rustc --version | grep -q "^rustc $want " || { echo "rustc $want required (rust-toolchain.toml), found $(rustc --version)"; exit 1; }

budgets:
    cargo nextest run -p mukke-server --profile budgets
    MUKKE_BUDGETS=1 pnpm -C apps/web vitest run --project unit -t budget

check: toolchain fmt-check deny lint test sqlx-check web

gen-api:
    cargo run -q -p mukke-server -- openapi > openapi.json
    pnpm -C apps/web gen:api

test-e2e *args:
    pnpm -C apps/web playwright test {{ args }}

watch:
    #!/usr/bin/env bash
    set -euo pipefail
    fingerprint() {
        find Cargo.toml crates apps/web/src -type f \
            \( -name '*.rs' -o -name '*.toml' -o -name '*.ts' -o -name '*.tsx' -o -name '*.css' -o -name '*.sql' \) \
            -exec ls -l --time-style=+%s {} + | md5sum
    }
    stamp=$(fingerprint)
    while true; do
        cargo nextest run --workspace || true
        pnpm -C apps/web test || true
        while [ "$stamp" = "$(fingerprint)" ]; do sleep 2; done
        stamp=$(fingerprint)
    done
