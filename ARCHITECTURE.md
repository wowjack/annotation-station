# Annotation Station — architecture

Annotation Station is a tool for qualitative coding (manual thematic analysis): a team
reads units of data — survey answers, code snapshots — and applies codes from a shared
codebook. It replaces a spreadsheet workflow and adds what spreadsheets lack: flexible
ways to walk through the data, an editable hierarchical codebook with colors, several
coders working side by side, a consensus layer, and inter-rater agreement statistics.

Related documents:

| Document | Answers |
|---|---|
| [`docs/USER_GUIDE.md`](docs/USER_GUIDE.md) | How do I use it? |
| [`docs/SPEC.md`](docs/SPEC.md) | What does the product do, feature by feature? |
| [`docs/FORMATS.md`](docs/FORMATS.md) | What exactly is on disk, and how do coder files combine? (normative) |
| [`crates/core/ARCHITECTURE.md`](crates/core/ARCHITECTURE.md) | How is the Rust core organized? |
| [`web/ARCHITECTURE.md`](web/ARCHITECTURE.md) | How is the web app organized? |
| [`SECURITY.md`](SECURITY.md) | What is trusted, what is not, and what are the accepted risks? |
| [`docs/VERSIONING.md`](docs/VERSIONING.md) | When do versions change, and what keeps old projects opening? |
| [`docs/TODO.md`](docs/TODO.md) | What is deliberately left for later? |

## 1. Principles

These decide most questions before they are asked.

1. **Local-first, no server.** The app is static files. Study data stays in a folder the
   user controls and never passes through any service of ours.
2. **The folder is the database.** A project is a folder of plain JSON. Whoever can read
   the folder can read the project, with or without this app.
3. **One writer per file.** Each coder's app writes only that coder's file. Combining
   people's work is therefore merging *files that never conflict*, which any sync client
   or a USB stick can transport.
4. **State is a function of the files.** No operation log, no hidden history. Delete the
   browser's storage and nothing is lost.
5. **A pure core.** All domain logic is a Rust library with no I/O, no clock and no
   randomness of its own. The UI and the storage layer are replaceable shells around it.
6. **The tool fits the data.** Two narrow plugin points — *importers* (how files become
   units) and *renderers* (how a field is drawn) — plus a *setup* (what the columns are for: how you walk
   through units) carry all the flexibility. Nothing else is pluggable.
7. **Loud failures.** A file that cannot be read, a statistic that is undefined, units
   left out of a comparison: each is reported, never silently skipped or defaulted.
8. **Small surface.** The app does what was asked and no more; `docs/TODO.md` lists what was
   consciously deferred.

## 2. System overview

```
 Browser tab — static files served from GitHub Pages; study data never leaves the machine
┌───────────────────────────────────────────────────────────────────────────────────────┐
│ web/   Svelte 5 + TypeScript                                                          │
│   screens/    home · new project · identity · workspace · compare · agreement · …     │
│   renderers/  text · code · diff-prev                         ← plugin point (Svelte) │
│   session/    sync driver: list, read, ask the core, write own file                   │
│   storage/    ProjectStore  →  DirectoryHandleStore (real folder | browser-private)   │
│   core/       typed wrapper over the WASM module                                      │
│         │  JSON requests and responses, byte arrays for file contents                 │
│ crates/wasm   wasm-bindgen bindings, no logic                                         │
│ crates/core   Rust, no I/O, deterministic                                             │
│   import/     long-table · wide-table · sheet-per-group        ← plugin point (Rust)  │
│   format/  merge  session  command  query  view  agreement  summary  export  diff     │
└───────────────────────────────────────────────────────────────────────────────────────┘
        │ File System Access API                      │ origin-private file system
        │ (Chrome, Edge)                              │ + .zip files passed on (every browser)
        ▼                                             ▼
   project folder ── local disk today; a synced lab drive later ──► other coders
```

## 3. Components

| Component | Responsibility | Language | Depends on | Details |
|---|---|---|---|---|
| `crates/core` | Everything about what the data *means*: importing, file formats, merging coder files, commands, view pages, agreement, summaries, exports | Rust | — | `crates/core/ARCHITECTURE.md` |
| `crates/wasm` | Expose the core to JavaScript | Rust | core | `crates/core/ARCHITECTURE.md` §5.3 |
| `web/src/lib/storage` | Read and write files in a project folder | TypeScript | browser file APIs | `web/ARCHITECTURE.md` §4 |
| `web/src/lib/session` | Keep a core session and the folder in step; supply time and entropy | TypeScript | storage, core | `web/ARCHITECTURE.md` §5–§6 |
| `web/src/lib/renderers` | Draw one field of one unit | Svelte | core (diff) | `web/ARCHITECTURE.md` §8 |
| `web/src/screens`, `components` | Everything the user sees | Svelte | session | `web/ARCHITECTURE.md` §7, `docs/SPEC.md` |
| `e2e/` | Browser end-to-end tests | Python | built app | `web/ARCHITECTURE.md` §14.2 |

## 4. How the parts work together

### 4.1 Creating a project

1. The user picks a destination folder and one or more source files.
2. The web app hands the files' bytes to an `ImportJob` in the core, asks the chosen
   importer for its options form, and re-asks after each change. The core returns a
   preview (first units, counts, warnings). The user describes what the columns are for: the
   project's setup.
3. On confirmation the core returns the bytes of `project.json`, with that setup, and
   `data/units.json`; the storage layer writes them. They are never written again.
4. The project opens (below).

### 4.2 Opening and coding

1. Storage reads `project.json`, `data/units.json` and every file in `coders/`; the core
   builds a session and reports on each file.
2. The user confirms who they are (an existing coder or a new one).
3. Screens ask the core for what they show (`Page`, `Codebook`, …).
4. A user action becomes one **command** to the core, with the current time and fresh
   entropy. The core updates the current coder's document, recomputes the effective
   state and bumps its revision; visible queries re-run.
5. About two seconds later the driver asks the core for a **save plan**; if the canonical
   bytes of the coder's file differ from what is on disk, it writes that one file.

### 4.3 Seeing other people's work

Every five seconds, and when the tab regains focus, the driver lists `coders/`, re-reads
files that changed and feeds them to the core. The effective state is recomputed from
all files; the UI updates. Whether a changed file arrived through a sync client, a
network share or someone copying it into the folder makes no difference.

Conflicting edits are settled by rules, not by people: the latest edit to each field
wins; structural contradictions (two groups moved into each other, a code merged both
ways) are resolved deterministically and flagged. The rules are `docs/FORMATS.md` §5.

### 4.4 Projects in the browser

The main way to use the app, in every browser: the same app, core and driver run against a
private working copy inside the browser. The user opens a project's `.zip`, which is joined into
the copy, and downloads the project as a `.zip` to share it. See `web/ARCHITECTURE.md` §10.

## 5. Repository layout

```
ARCHITECTURE.md  SECURITY.md  README.md  CLAUDE.md
TESTING.md
flake.nix  flake.lock  .envrc
justfile  rust-toolchain.toml  Cargo.toml  Cargo.lock  clippy.toml
crates/
  core/     ARCHITECTURE.md  src/  tests/ (fixtures, golden files, simulation)
  wasm/     src/lib.rs
  bench/    src/lib.rs  run.mjs     performance budgets in a release WASM build
web/        ARCHITECTURE.md  package.json  index.html  src/  tests/
e2e/        pytest-playwright tests, fixtures, tool configuration (pyproject.toml)
docs/       SPEC.md  FORMATS.md  VERSIONING.md  USER_GUIDE.md  TODO.md
.github/workflows/         ci.yml  deploy.yml
```

## 6. Technology choices

| Choice | Reason | Alternatives considered |
|---|---|---|
| Static web app, no backend | Study data must stay under the lab's control; nothing to host or maintain | A hosted backend with accounts and live sync (rejected: hosting, maintenance, data on a server) |
| Project folder + one file per coder | Works with any transport, never conflicts, human-readable | Single project file with manual merging; SQLite; an operation log; an off-the-shelf CRDT library (rejected: opaque formats or needless machinery at this scale) |
| Rust core compiled to WASM | Preferred language; one artifact shared by web, a future desktop shell and a future CLI; untrusted files parsed in a memory-safe language; property-testable | All-JavaScript core; TypeScript core; Rust UI framework |
| Svelte 5 + TypeScript + Vite | Chosen by the project owner for the UI. Types generated from Rust keep the boundary checked | Vanilla JS with web components (the `CLAUDE.md` default); other frameworks |
| shadcn-svelte | Accessible components whose source lives in the repo | Headless Bits UI only; Flowbite Svelte |
| Shiki, loaded on demand | Token output (no HTML strings); only downloaded when a code renderer is used | syntect inside the core (larger WASM for everyone); highlight.js |
| GitHub Pages | Free static hosting, deploys from `main` | A lab server |
| Nix flake for the toolchain | Reproducible environment, required by `CLAUDE.md` | — |
| Python `pytest-playwright` for end-to-end tests | nixpkgs ships it matched to its browser builds | `@playwright/test` (needs version pinning against nixpkgs) |

Two of these depart from the defaults in `CLAUDE.md` (vanilla HTML/CSS/JS for web
projects; minimal dependencies) by explicit decision of the project owner: the Svelte +
TypeScript UI and the component kit. Everything else follows it.

## 7. Dependencies

Core crates and their justification are listed in `crates/core/ARCHITECTURE.md` §16.

Web runtime packages: `svelte`, `bits-ui` and the small helpers shadcn-svelte components
import (`cn`, shadcn's replacement for `clsx` + `tailwind-merge`; `tailwind-variants`; the
icon package `@lucide/svelte`), `paneforge`, `svelte-sonner`, `shiki`. Build-time:
`vite`, `@sveltejs/vite-plugin-svelte`, `typescript`, `svelte-check`, `tailwindcss`,
`@tailwindcss/vite`, `vitest`, `@tsconfig/svelte`, `@types/node` (Vitest and the Vite
config run in Node), `shadcn-svelte` (its `tailwind.css` defines the variants and
animations the components use; it also provides the CLI that adds components) and
`tw-animate-css` (the components' enter/exit animations). Tests only: `axe-core` (the
accessibility rules the end-to-end tests run; MPL-2.0, no dependencies, not in the build). shadcn-svelte's default font
package is deliberately not used: the system font stack needs no download.

TypeScript is pinned to 6.0: `svelte-check` 4.7 does not support TypeScript 7.

Biome (formatter and linter for the web code) comes from `flake.nix`, not npm, so it is
pinned with the rest of the toolchain and npm downloads no platform-specific binary for it.

Policy: lockfiles are committed; installs use the lockfile exactly; a new dependency
needs a sentence of justification in the relevant architecture document.

## 8. Toolchain and commands

`flake.nix` provides the whole environment:

- Rust (stable, pinned by `rust-toolchain.toml`) with the `wasm32-unknown-unknown`
  target, clippy and rustfmt, through `rust-overlay`;
- `wasm-bindgen-cli` at exactly the version of the `wasm-bindgen` crate in `Cargo.lock`
  (the two must match; `crates/wasm/Cargo.toml` pins the crate with `=`);
- Node.js and npm; `just`; Biome; `cargo-audit`;
- Python with `pytest`, `playwright` and `pytest-playwright`, using nixpkgs' browser
  builds; `ruff`.

| Command | Does |
|---|---|
| `just dev` | build the WASM module (debug) and start the Vite dev server |
| `just build` | release WASM + production web build into `web/dist` |
| `just test` | `cargo test` and Vitest |
| `just test-deep` | the core's property tests and simulation at 10 000 cases (release) |
| `just bench` | time the core against its budgets in a release WASM build (not in `ci`) |
| `just e2e` | build, serve, run the end-to-end tests |
| `just lint` | `cargo fmt --check`, `cargo clippy -- -D warnings` (native and wasm32), Biome, `svelte-check` + `tsc`, `ruff`, and a check that no HTML or code sink (SECURITY.md §6.3) appears in `web/src` |
| `just fmt` | apply rustfmt, Biome and ruff |
| `just gen` | regenerate TypeScript types from Rust |
| `just audit` | known vulnerabilities in the locked dependencies (needs the network; not in `ci`) |
| `just ci` | what `ci.yml` runs |
| `just clean` | remove build outputs and `web/node_modules` |

`TESTING.md` explains each kind of test and how to add one.

**Spike S4 (M0): Biome is the web formatter and linter.** Biome 2.4 with
`html.experimentalFullSupportEnabled` formats and lints Svelte 5 components including
their templates (runes, snippets, `{#each}` with keys, `{@const}`, `{#await}`, `bind:`,
`style:`, `class:`). Its output was checked to compile under `svelte-check` and to be
stable under a second format. Configuration (`web/biome.json`):

- full Svelte support is marked experimental by Biome; without it, Biome sees only the
  `<script>` block and reports every import used only in the template as unused;
- `noUnusedFunctionParameters` is off for `.svelte` files: Biome wrongly reports
  snippet parameters as unused (`svelte-check` covers unused parameters correctly);
- the CSS parser has Tailwind directives enabled for `app.css`;
- script and style blocks are indented and the default style (tabs, double quotes)
  matches what the shadcn-svelte CLI generates, so `just fmt` changes added components
  very little (it merges and sorts their exports).

Biome has no rule against `{@html}`; `just lint` enforces SECURITY.md §6.3 with a plain
search instead.

## 9. Testing strategy

| Component | How it is tested | Where |
|---|---|---|
| Core: formats, merge, commands | Unit tests; property tests (join laws, order-independence, never panics, truncation always detected) | `crates/core` |
| Core: sync correctness | Seeded multi-replica simulation against a fake folder with injected faults; replicas must converge and never write a foreign or unreadable file | `crates/core/tests/simulation.rs` |
| Core: importers, exports | Fixture files compared with golden outputs | `crates/core/tests/fixtures` |
| Core: agreement | Published reference values, cross-checked against an independent implementation | `crates/core/tests/fixtures/agreement` |
| Rust ↔ TypeScript types | `just gen` must leave the tree unchanged | CI |
| Web: storage, driver, wrapper | Vitest with fakes and the real WASM core | `web/tests` |
| Accessibility | axe-core on every screen in both themes; by hand with a screen reader (`TESTING.md`) | `e2e/test_accessibility.py` |
| Content-Security-Policy, Trusted Types | Attempts to break the policy in all three browsers | `e2e/test_security.py` |
| Whole app | pytest-playwright; the folder picker is replaced by a browser-private directory, so no native dialog appears; two pages act as two coders | `e2e/` |
| Projects in the browser | `test_project_file.py` in all three engines; `test_browser_mode.py` on Playwright's Firefox and, with a stand-in for OPFS, WebKit; Safari itself by hand (`TESTING.md`) | `e2e/` |
| Real disks and sync clients | Manual checklist | `TESTING.md` |

Details: `crates/core/ARCHITECTURE.md` §17, `web/ARCHITECTURE.md` §14. `TESTING.md`
says how to run tests, add new ones and start the development environment, and which tests
cover each acceptance criterion.

## 10. Deployment

GitHub Actions, using the flake for the environment:

- `ci.yml` on every push and pull request: `nix develop -c just ci`.
- `audit.yml` on every push and pull request, and every Monday: `nix develop -c just audit`.
- `deploy.yml` on push to `main`: `just build`, then publish `web/dist` to GitHub Pages.

Vite's `base` is the repository path. Assets are content-hashed; `index.html` is not, so
a reload always fetches the current app. There is no service worker.

Releases follow semantic versioning (`docs/VERSIONING.md`). Every file says which format version
wrote it; the core converts older versions step by step when it reads them, and every released
version is a frozen project its tests open. Before working in a project from an earlier major
version, the web app keeps its files as they were and says what changed.

## 11. Extension points

| To add… | Do this | Touches |
|---|---|---|
| a data layout | write an importer module | `crates/core/src/import/` only (`crates/core/ARCHITECTURE.md` §11.4) |
| a way to display a field | write a renderer component | `web/src/lib/renderers/` only (`web/ARCHITECTURE.md` §8.4) |
| a way to walk through data | change what the columns are for, when creating the project or in Project info | no code |
| a storage back end (desktop shell) | implement `ProjectStore` | `web/src/lib/storage/` only |

## 12. Key decisions and their consequences

Decisions that are easy to forget the reason for.

- **A coder file holds only its owner's writes.** It keeps files small and authorship
  obvious. The price: a code's name lives only in the files of people who edited it, so
  deleting a coder file can orphan codes (they show as "(unknown code)").
- **Whole-set registers for a unit's codes and for consensus.** A unit's codes are one
  value replaced as a whole. This is simplest to read in the file and guarantees the
  consensus for a unit is always a set somebody actually chose. The price: if one coder
  edits the same unit on two unsynced devices, the later set wins entirely.
- **"Coded" means "has at least one code."** There is no done-marker. A unit a coder
  looked at and judged empty is indistinguishable from one they have not reached unless
  the team uses an explicit code such as "None". Agreement reports how many units were
  excluded for this reason.
- **Other coders' codes are always visible.** Chosen for convenience; it means agreement
  figures do not measure fully independent coding.
- **The setup is shared, filters are not.** What the columns are for is a fact about the data,
  the same for everybody. A change to it lives in a coder file and merges like the codebook,
  because `project.json` is written once. What a coder looks at right now (groups picked,
  filters, search, layout) is theirs, so there are no saved views to manage.
- **Node kind is fixed by id.** A code cannot become a group; make a group and move the
  code into it.
- **No undo.** Code toggles are self-inverse; deletions and merges are
  restorable from the "Deleted / merged" list.
- **No encryption.** Access control is whatever protects the folder.
- **Identity is self-declared.** Anyone with the folder can act as anyone.

## 13. Risks and early checks

| Risk | Check | When |
|---|---|---|
| `calamine` or `rust_xlsxwriter` does not build for `wasm32-unknown-unknown` | Spike S1: both work; rust_xlsxwriter needs its `wasm` feature (`crates/core/ARCHITECTURE.md` §16) | M0, done |
| Real-disk behavior of `createWritable` (swap files, crash leftovers, error names, permission persistence) differs from the documentation | Manual checklist on a local disk | M3 |
| OPFS writes behave differently in WebKit or Firefox | Spike S2: Firefox matches Chromium; Playwright's WebKit has no OPFS (`web/ARCHITECTURE.md` §10), so Safari needs the manual checklist in `TESTING.md` | M0 and M9, done; Safari check open |
| Safari deletes browser-private storage after seven days without use | Documented; warning in the Export dialog; download prompt | M9 |
| Rebuilding the effective state on every change is too slow | Benchmark at 5 coders × 5 000 units | M2 |
| A sync client mishandles swap files or replacements | Manual checklist for that client | when the lab picks one |
| Wrong identity chosen on a shared machine | Picker at every open, name always visible | M3 |
