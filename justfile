# Run inside the dev shell (`nix develop`, or automatically with direnv).
# See TESTING.md for what each kind of test covers.

set shell := ["bash", "-euo", "pipefail", "-c"]

wasm_pkg := "web/src/lib/core/pkg"
agreement := "crates/core/tests/fixtures/agreement"
ts_types := "web/src/lib/core/types.ts"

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
    cargo test --workspace
    cd web && npm test

# Build, serve and run the end-to-end tests (Chromium, Firefox, WebKit), several at a time
e2e *args: build
    pytest e2e --numprocesses auto --maxprocesses 8 {{ args }}

# Property tests and the multi-replica simulation with 10 000 cases each (release)
test-deep:
    PROPTEST_CASES=10000 cargo test --release -p annotation-station-core

# Time the core against its performance budgets in a release WASM build
bench:
    cargo build -p annotation-station-bench --target wasm32-unknown-unknown --release
    wasm-bindgen --target web --out-dir target/bench-pkg target/wasm32-unknown-unknown/release/annotation_station_bench.wasm
    node crates/bench/run.mjs

# Freeze a project of this version of the formats, and what it opens to (docs/VERSIONING.md)
freeze-fixture:
    cargo test -p annotation-station-core --test suite compat::freeze_fixture -- --ignored
    BLESS=1 cargo test -p annotation-station-core --test suite compat::

# Rerun the agreement fixtures through R's irr package and store its answers beside them
agreement-reference:
    nix develop .#agreement-reference --command Rscript {{ agreement }}/reference.R {{ agreement }} > {{ agreement }}/reference.csv.new
    mv {{ agreement }}/reference.csv.new {{ agreement }}/reference.csv

# Formatters in check mode, linters and type checkers
lint: locked (wasm "debug") web-deps
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p annotation-station-wasm --target wasm32-unknown-unknown -- -D warnings
    cd web && biome ci .
    cd web && npm run check
    ruff format --check e2e
    ruff check e2e
    @just check-no-html-sinks

# Apply formatters
fmt: web-deps
    cargo fmt --all
    cd web && biome check --write .
    ruff format e2e
    ruff check --fix e2e

# Regenerate TypeScript types from Rust. Values cross the boundary as JSON, so 64-bit
# integers are JavaScript numbers (stamps stay below 2^53, docs/FORMATS.md §1.4).
gen:
    rm -f {{ ts_types }}
    TS_RS_EXPORT_DIR="$PWD/web/src/lib/core" TS_RS_LARGE_INT=number cargo test -p annotation-station-core --features typegen --lib export_bindings

# Known vulnerabilities in the locked Rust and npm dependencies. Needs the network, and
# its answer changes when an advisory is published, so it is a CI job of its own.
audit:
    cargo audit --deny warnings
    cd web && npm audit

# Everything CI runs
ci: lint test test-deep check-gen e2e

# Remove build outputs and installed web dependencies
clean:
    cargo clean
    rm -rf web/dist {{ wasm_pkg }} web/node_modules test-results
    find . -name __pycache__ -o -name .pytest_cache | xargs rm -rf

# Compile crates/wasm and generate its JavaScript bindings. Debug builds include the
# test-only `panicForTest` export; release builds never do.
[private]
wasm profile:
    cargo build -p annotation-station-wasm --target wasm32-unknown-unknown {{ if profile == "release" { "--release" } else { "--features test-hooks" } }}
    wasm-bindgen --target web {{ if profile == "release" { "--remove-name-section" } else { "" } }} --out-dir {{ wasm_pkg }} target/wasm32-unknown-unknown/{{ profile }}/annotation_station_wasm.wasm

# Fail if Cargo.lock does not fit the manifests, before anything updates it silently.
# (`npm ci` does the same for package-lock.json.)
[private]
locked:
    cargo metadata --locked --format-version 1 > /dev/null

# Install web dependencies from the lockfile when it changed
[private]
web-deps:
    cd web && { [ node_modules/.package-lock.json -nt package-lock.json ] || npm ci; }

# `just gen` must not change the committed types
[private]
check-gen: gen
    @test -z "$(git status --porcelain -- {{ ts_types }})" || { git status --short -- {{ ts_types }}; echo "Generated types are out of date: run 'just gen' and commit."; exit 1; }

# SECURITY.md §6.3: no HTML or code sinks in the web app
[private]
check-no-html-sinks:
    #!/usr/bin/env bash
    set -uo pipefail
    grep -rnE '\{@html|innerHTML|outerHTML|insertAdjacentHTML|document\.write|new Function|\beval\(' web/src --exclude-dir=pkg
    case $? in
        0) echo "Forbidden HTML/code sink found (SECURITY.md §6.3)."; exit 1 ;;
        1) exit 0 ;;
        *) echo "grep failed"; exit 2 ;;
    esac
