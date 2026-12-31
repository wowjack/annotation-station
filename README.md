# Annotation Station

A local web tool for qualitative coding in a small team. No data leaves your machine, except in the
project files you send each other.

**Using the app:** [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md).

## What it does

- Imports CSV, TSV and XLSX data files, and adds units from more files later.
- Walks through the units as the project describes them (which columns group, order and show
  them, which holds codes), one at a time, in a list or in a table. Filters find, for example,
  everything without a code or with a certain one. Source code can have syntax colors or show the
  changes since the previous snapshot, and one key switches between the two.
- Applies codes by mouse or keyboard, one unit at a time or many, with comments and flags. "Nothing
  applies" tells a unit without a fitting code from one not coded yet.
- **Merges teammates' project files.** Everything new in a file (coders, codes, codings, units,
  comments, consensus, settings) can be looked at, taken in or left out. Conflicts are settled side
  by side, codes that two people made twice become one, and a merge can be undone.
- Keeps the team's codebooks: groups, colors, moving, merging, deleting and restoring, comments on
  codes; new versions as copies, what changed between two, switching your codings over, locking, and
  merging two codebooks into one.
- Lists the units to look at again after the codebook or a unit has changed.
- Compares coders, records a consensus, and computes percent agreement, Cohen's and Fleiss'
  κ, Krippendorff's α and code frequencies. Coders can code independently: what others said about a
  unit is withheld until one has coded it.
- Exports codes, a workbook, the codebook, the figures, and the whole project.

The project is kept in the browser while you work, and passed on as one `.zip`. There is no main copy:
anyone can merge with anyone, in any order.

## Quick start

Uses Nix with flakes. You can probably globally install dependencies if not using nix.

```sh
nix develop     # Or use direnv
just dev        # http://localhost:5173/annotation-station/
```

| Command | Does |
|---|---|
| `just dev` | Build the WASM core (debug) and start the dev server |
| `just build` | Production build into `web/dist` |
| `just test` | Rust tests and Vitest |
| `just test-deep` | The core's property tests at 10 000 cases |
| `just bench` | Time the core against its performance budgets |
| `just e2e` | Build, then browser tests in Chromium, Firefox and WebKit |
| `just lint` | All formatters (check mode), linters and type checkers |
| `just fmt` | Apply formatters |
| `just gen` | Regenerate TypeScript types from Rust |
| `just freeze-fixture` | Keep a project of a new version of the file formats for the tests |
| `just agreement-reference` | Recompute the agreement reference values with R's `irr` (downloads R) |
| `just audit` | Look for known vulnerabilities in the dependencies (needs the network) |
| `just check` | Every check there is, as CI runs them: lint, all tests, generated types |
| `just clean` | Remove build outputs and installed web dependencies |

How to run, write and debug each kind of test: [`TESTING.md`](TESTING.md).

## Documents

| Read this                                                    | For                                                                            |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------ |
| [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md)                   | How to use the app                                                             |
| [`ARCHITECTURE.md`](ARCHITECTURE.md)                         | The system: principles, components, how they interact, how they are tested     |
| [`docs/SPEC.md`](docs/SPEC.md)                               | What the app does, feature by feature, with acceptance criteria                |
| [`docs/FORMATS.md`](docs/FORMATS.md)                         | The on-disk formats and the rules for combining coders' files (normative)      |
| [`docs/VERSIONING.md`](docs/VERSIONING.md)                   | Version numbers, what each kind of release may change, how to release          |
| [`CHANGELOG.md`](CHANGELOG.md)                               | What changed in each release                                                   |
| [`crates/core/ARCHITECTURE.md`](crates/core/ARCHITECTURE.md) | The Rust core: modules, API, importer plugin interface, statistics             |
| [`web/ARCHITECTURE.md`](web/ARCHITECTURE.md)                 | The web app: storage, saving, renderer plugin interface, screens               |
| [`SECURITY.md`](SECURITY.md)                                 | Trust boundaries, threats, accepted risks                                      |
| [`TESTING.md`](TESTING.md)                                   | Development environment and tests                                              |
| [`CLAUDE.md`](CLAUDE.md)                                     | Development conventions for this repository                                    |

## Deployment

Every push to `main` publishes `web/dist` to GitHub Pages (`.github/workflows/deploy.yml`).
Version numbers, what each kind of release may change and how to release:
[`docs/VERSIONING.md`](docs/VERSIONING.md).
