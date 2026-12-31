# Run inside the dev shell (`nix develop`, or automatically with direnv).
# See TESTING.md for what each kind of test covers.

set shell := ["bash", "-euo", "pipefail", "-c"]

wasm_pkg := "web/src/lib/core/pkg"
agreement := "crates/core/tests/fixtures/agreement"
ts_types := "web/src/lib/core/types.ts"
made_types := "target/types"

# List the recipes
default:
    @just --list

# Build the WASM module (debug) and start the Vite dev server
dev: (wasm "debug") web-deps
    cd web && npm run dev

# Release WASM module and production web build into web/dist
build: (wasm "release") web-deps
    cd web && npm run build

# Rust tests and Vitest
test: (wasm "debug") web-deps
    cargo test --locked --workspace
    cd web && npm test

# Build, serve and run the end-to-end tests (Chromium, Firefox, WebKit), several at a time
[positional-arguments]
e2e *args: build
    pytest e2e --numprocesses auto --maxprocesses 8 "$@"

# Property tests and the multi-replica simulation with 10 000 cases each (release)
test-deep:
    PROPTEST_CASES=10000 cargo test --locked --release -p annotation-station-core

# Time the core against its performance budgets in a release WASM build
bench:
    cargo build --locked -p annotation-station-bench --target wasm32-unknown-unknown --release
    wasm-bindgen --target web --out-dir target/bench-pkg target/wasm32-unknown-unknown/release/annotation_station_bench.wasm
    node crates/bench/run.mjs

# Freeze a project of this version of the formats, and what it opens to (docs/VERSIONING.md)
freeze-fixture:
    cargo test -p annotation-station-core --test suite compat::freeze_fixture -- --ignored
    BLESS=1 cargo test -p annotation-station-core --test suite compat::

# Rerun the agreement fixtures through R's irr package and store its answers beside them
agreement-reference:
    #!/usr/bin/env bash
    set -euo pipefail
    new=$(mktemp)
    trap 'rm -f "$new"' EXIT
    nix develop .#agreement-reference --command Rscript {{ agreement }}/reference.R {{ agreement }} > "$new"
    cat "$new" > {{ agreement }}/reference.csv

# Formatters in check mode, linters and type checkers
lint: locked (wasm "debug") web-deps
    cargo fmt --all --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p annotation-station-core --all-targets --features typegen -- -D warnings
    cargo clippy --locked -p annotation-station-wasm -p annotation-station-bench --target wasm32-unknown-unknown -- -D warnings
    cargo clippy --locked -p annotation-station-wasm --target wasm32-unknown-unknown --features test-hooks -- -D warnings
    biome ci .
    cd web && npm run check
    ruff format --check e2e
    ruff check e2e
    basedpyright --project e2e

# Apply formatters
fmt: web-deps
    cargo fmt --all
    biome check --write .
    ruff format e2e
    ruff check --fix e2e

# Regenerate TypeScript types from Rust
gen: made-types
    cp {{ made_types }}/types.ts {{ ts_types }}

# Its answer changes when an advisory is published, so it is a CI job of its own.
#
# Known vulnerabilities in the locked Rust and npm dependencies (needs the network)
audit:
    cargo audit --deny warnings
    cd web && npm audit

# Every check there is, which is what CI runs
check: lint test test-deep check-gen e2e

alias ci := check

# Remove build outputs and installed web dependencies
clean:
    cargo clean
    rm -rf web/dist {{ wasm_pkg }} web/node_modules test-results e2e/test-results
    rm -rf .ruff_cache e2e/.ruff_cache .pytest_cache e2e/.pytest_cache e2e/__pycache__

# Compile crates/wasm and generate its JavaScript bindings. Debug builds include the
# test-only `panicForTest` export; release builds never do.
[private]
wasm profile:
    cargo build --locked -p annotation-station-wasm --target wasm32-unknown-unknown {{ if profile == "release" { "--release" } else { "--features test-hooks" } }}
    wasm-bindgen --target web {{ if profile == "release" { "--remove-name-section" } else { "" } }} --out-dir {{ wasm_pkg }} target/wasm32-unknown-unknown/{{ profile }}/annotation_station_wasm.wasm

# Fail if Cargo.lock does not fit the manifests, before anything updates it silently.
# (`npm ci` does the same for package-lock.json.)
[private]
locked:
    cargo metadata --locked --format-version 1 > /dev/null

# Install web dependencies from the lockfile when it or package.json changed. `npm ci` fails if
# the two do not fit.
[private]
web-deps:
    #!/usr/bin/env bash
    set -euo pipefail
    cd web
    installed=node_modules/.package-lock.json
    if ! [[ $installed -nt package-lock.json && $installed -nt package.json ]]; then npm ci; fi

# The types in the web app must be the ones that Rust gives now
[private]
check-gen: made-types
    @diff -u {{ ts_types }} {{ made_types }}/types.ts || { echo "Generated types are out of date: run 'just gen'."; exit 1; }

# Makes the TypeScript types, beside the ones in the web app. Values cross the boundary as JSON, so
# 64-bit integers are JavaScript numbers (stamps stay below 2^53, docs/FORMATS.md §1.4).
[private]
made-types:
    rm -rf {{ made_types }}
    TS_RS_EXPORT_DIR="$PWD/{{ made_types }}" TS_RS_LARGE_INT=number cargo test --locked -p annotation-station-core --features typegen --lib export_bindings
