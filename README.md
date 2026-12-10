# Annotation Station

A local-first tool for qualitative coding: a small team reads units of data (survey
answers, code snapshots), applies codes from a shared hierarchical codebook, compares
their work, records a consensus and measures agreement. It runs in the browser with no
server; a project is a folder of plain JSON files that the team shares however it likes.

> **Status: milestones M0–M9.** You can create a project from a CSV,
> TSV or XLSX file, open it from its folder, choose who you are, and code it together:
> walk the units in shared views (filters, grouping, order, focus/list/table layouts),
> apply codes one at a time or in bulk, write notes, flag units for discussion, search,
> and build the codebook (groups, colors, moving, deleting and restoring, merging).
> Source code can be shown with syntax colors, or as the changes since the previous
> snapshot. Teammates' work appears within seconds. Everyone's codes can be compared side by
> side and a consensus recorded. Agreement statistics (percent agreement, Cohen's and
> Fleiss' κ, Krippendorff's α) and code frequencies are computed for any set of units.
> Codes, a workbook, the codebook, agreement figures, frequencies and the whole project can
> be exported, and a codebook imported into another project. Chrome and Edge work in the
> project folder directly; Firefox and Safari keep a private copy in the browser, and you
> download your coder file to share it (not yet checked in Safari itself).
> `just ci` passes locally; the CI run and the first
> deployment happen when this is pushed. See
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
| `just agreement-reference` | Recompute the agreement reference values with R's `irr` (downloads R) |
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
