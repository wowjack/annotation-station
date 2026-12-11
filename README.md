# Annotation Station

A local-first tool for qualitative coding: a small team reads units of data (survey
answers, code snapshots), applies codes from a shared hierarchical codebook, compares
their work, records a consensus and measures agreement. It runs in the browser with no
server; a project is one `.zip` file, or a folder, of plain JSON that the team shares however it
likes.

> **Status: version 1.0.0.** Everything in [`docs/SPEC.md`](docs/SPEC.md) is implemented and
> tested automatically: working in a folder in Chromium, and with project files in Chromium,
> Firefox and (with stand-in storage) WebKit. Not checked yet, because it needs a
> person: the app on real disks and synced folders, in Safari itself, and with a screen
> reader ([`TESTING.md`](TESTING.md), "Manual checks"). Open problems are in
> [`docs/ROADMAP.md`](docs/ROADMAP.md).

**Using the app:** [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md).

## What it does

- Imports CSV, TSV and XLSX files in three layouts.
- Walks through the units as the project describes them (which columns group, order and show
  them, which holds codes), one at a time, in a list or in a table. Filters find, for example,
  everything without a code or with a certain one. Source code can have syntax colors or show the changes since the previous snapshot.
- Applies codes by mouse or keyboard, one unit at a time or many, with notes and flags.
- Keeps one codebook for the team: groups, colors, moving, merging, deleting and restoring.
- Compares coders, records a consensus, and computes percent agreement, Cohen's and Fleiss'
  κ, Krippendorff's α and code frequencies.
- Exports codes, a workbook, the codebook, the figures, and the whole project.

The project is kept in the browser while you work, and shared by sending its `.zip`; opening a
teammate's file adds their work to yours. Two copies that were coded apart can also be merged into
a new file, which is refused with the reasons if it would change anything in either. Chrome and Edge can also work directly in a project
folder that the team syncs.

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
| `just audit` | Look for known vulnerabilities in the dependencies (needs the network) |
| `just ci` | What the CI workflow runs: lint, all tests, generated types |
| `just clean` | Remove build outputs and installed web dependencies |

How to run, write and debug each kind of test: [`TESTING.md`](TESTING.md).

## Documents

| Read this | For |
|---|---|
| [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md) | How to use the app |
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
