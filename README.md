# Annotation Station

A local-first tool for qualitative coding: a small team reads units of data (survey
answers, code snapshots), applies codes from a shared hierarchical codebook, compares
their work, records a consensus and measures agreement. It runs in the browser with no
server; a project is a folder of plain JSON files that the team shares however it likes.

> **Status: milestones M0–M2.** The toolchain, workspace, web scaffold, tests and CI
> exist. The core imports CSV, TSV and XLSX files, and implements coder files, merging
> everyone's work, sessions, commands and the first queries. The app itself still only
> shows the core's version. `just ci` passes locally; the CI
> run and the first deployment happen when this is pushed. See
> [`docs/ROADMAP.md`](docs/ROADMAP.md) for outcomes and open problems.

## Quick start

Requires Nix with flakes (`x86_64-linux`). Everything else comes from `flake.nix`.

```sh
nix develop     # or `direnv allow` once
just dev        # http://localhost:5173/annotation-station/
```

| Command | Does |
|---|---|
| `just dev` | Build the WASM core (debug) and start the dev server |
| `just build` | Production build into `web/dist` |
| `just test` | Rust tests and Vitest |
| `just test-deep` | The core's property tests and simulation at 10 000 cases |
| `just bench` | Time the core against its performance budgets |
| `just e2e` | Build, then browser tests in Chromium, Firefox and WebKit |
| `just lint` | All formatters (check mode), linters and type checkers |
| `just fmt` | Apply formatters |
| `just gen` | Regenerate TypeScript types from Rust |
| `just ci` | Everything CI runs |
| `just clean` | Remove build outputs and installed web dependencies |

How to run, write and debug each kind of test: [`TESTING.md`](TESTING.md).

## Documents

| Read this | For |
|---|---|
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | The system: principles, components, how they interact, how they are tested |
| [`docs/SPEC.md`](docs/SPEC.md) | What version 1 does, feature by feature, with acceptance criteria |
| [`docs/FORMATS.md`](docs/FORMATS.md) | The on-disk formats and the rules for combining coders' files (normative) |
| [`crates/core/ARCHITECTURE.md`](crates/core/ARCHITECTURE.md) | The Rust core: modules, API, importer plugin interface, statistics |
| [`web/ARCHITECTURE.md`](web/ARCHITECTURE.md) | The web app: storage, sync driver, renderer plugin interface, screens |
| [`SECURITY.md`](SECURITY.md) | Trust boundaries, threats, accepted risks |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Milestones, spike outcomes, open problems, what is deliberately left for later |
| [`TESTING.md`](TESTING.md) | Development environment and tests |
| [`CLAUDE.md`](CLAUDE.md) | Development conventions for this repository |

## Deployment

Every push to `main` publishes `web/dist` to GitHub Pages
(`.github/workflows/deploy.yml`). One-time repository setting: **Settings → Pages →
Source: GitHub Actions**.
