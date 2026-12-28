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

1. **Local-first, no server.** The app is static files. Study data stays in the browser and
   in the files the user downloads, and never passes through any service of ours.
2. **Files are the database.** A project is a few files of plain JSON, passed on as one
   `.zip`. Whoever has it can read the project, with or without this app.
3. **One writer per file.** Each coder's app writes only that coder's file, so two copies of
   a project never differ in a file that two people wrote to.
4. **State is a function of the files.** No operation log, no hidden history.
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
│   screens/    home · new project · identity · workspace · merge · compare · …         │
│   renderers/  text · code · diff-prev                         ← plugin point (Svelte) │
│   merge/      what is new in a teammate's file, and what I decide about it            │
│   session/    open a project, save my own file, replace all files after a merge       │
│   storage/    the projects kept in this browser                                       │
│   core/       typed wrapper over the WASM module                                      │
│         │  JSON requests and responses, byte arrays for file contents                 │
│ crates/wasm   wasm-bindgen bindings, no logic                                         │
│ crates/core   Rust, no I/O, deterministic                                             │
│   import/     long-table · wide-table · sheet-per-group        ← plugin point (Rust)  │
│   format/  merge/  incoming/  session  command/  query/  view/  agreement  summary …  │
└───────────────────────────────────────────────────────────────────────────────────────┘
        │ origin-private file system                  │ files chosen and downloaded
        ▼                                             ▼
   the projects in this browser                  project .zip ◄──► other coders
```

## 3. Components

| Component | Responsibility | Language | Depends on | Details |
|---|---|---|---|---|
| `crates/core` | Everything about what the data *means*: importing, file formats, combining coder files, what is new in another copy and what comes of taking it in, commands, view pages, agreement, summaries, exports | Rust | — | `crates/core/ARCHITECTURE.md` |
| `crates/wasm` | Expose the core to JavaScript | Rust | core | `crates/core/ARCHITECTURE.md` §5.3 |
| `web/src/lib/storage` | Keep the files of projects in the browser | TypeScript | origin-private file system | `web/ARCHITECTURE.md` §4 |
| `web/src/lib/session` | Open a project for one tab, save the coder's own file, replace all files completely or not at all; supply time and entropy | TypeScript | storage, core | `web/ARCHITECTURE.md` §5–§6 |
| `web/src/lib/merge` | The merge viewer, and keeping a merge for later | Svelte | session, core | `web/ARCHITECTURE.md` §7.1 |
| `web/src/lib/renderers` | Draw one field of one unit | Svelte | core (diff) | `web/ARCHITECTURE.md` §8 |
| `web/src/screens`, `components` | Everything the user sees | Svelte | session | `web/ARCHITECTURE.md` §7, `docs/SPEC.md` |
| `e2e/` | Browser end-to-end tests | Python | built app | `web/ARCHITECTURE.md` §14.2 |

## 4. How the parts work together

### 4.1 Creating a project

1. The user picks a source file.
2. The web app hands the files' bytes to an `ImportJob` in the core, asks the chosen
   importer for its options form, and re-asks after each change. The core returns a
   preview (first units, counts, warnings). The user describes what the columns are for: the
   project's setup.
3. On confirmation the core returns the bytes of `project.json`, with that setup, and of a
   data file with the units; the storage layer writes them. They are never written again.
4. The project opens (below).

Units of another file can be added later in the same way (`docs/SPEC.md` §2.7). They come in a data
file of their own, so the first one stays as it is.

### 4.2 Opening and coding

1. The app takes the project for this tab alone and reads all its files. The core checks
   every one and builds a session, or refuses the project.
2. The user confirms who they are (an existing coder or a new one).
3. Screens ask the core for what they show (`Page`, `Codebook`, …).
4. A user action becomes one **command** to the core, with the current time and fresh
   entropy. The core updates the current coder's document, recomputes the effective
   state and bumps its revision; visible queries re-run.
5. At most two seconds later the coder's own file is written. No other file ever is.

### 4.3 Passing a project on, and merging

1. The core packs all files into one `.zip`, which the user downloads and sends. It has everyone's
   work as that copy has it. Whoever does not have the project yet opens the file.
2. Whoever has it already gets to see **what is new**. The core compares both copies, value by value.
   From the stamps it knows whether one copy knew of the other's change, which makes it an ordinary
   change, or not, which makes it a conflict. Nothing is written meanwhile.
3. They decide what comes in. **Everyone's files are then joined as they are**, and what was decided
   otherwise is written into the file of whoever decided, as changes of their own. So nobody's work
   is altered by others, merges can happen in any order and between any two people, and whoever gets
   the result next finds these decisions as ordinary changes.
4. The web app stores the complete result before it replaces the files of the project. So a merge
   applies completely or not at all. The project as it was before is kept, to undo it.

What a project says is computed from all its coder files: the latest edit to each field wins, and
structural contradictions (two groups moved into each other, a code merged both ways) are resolved
deterministically and flagged. These rules are in `docs/FORMATS.md` §5, those of taking in another
copy in §5.14.

## 5. Repository layout

```
ARCHITECTURE.md  SECURITY.md  README.md  CLAUDE.md
TESTING.md
flake.nix  flake.lock  .envrc
justfile  rust-toolchain.toml  Cargo.toml  Cargo.lock  clippy.toml
crates/
  core/     ARCHITECTURE.md  src/  tests/ (fixtures, golden files)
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
| One file per coder, all in one `.zip` | Works with any transport, never conflicts, human-readable | Single project file with manual merging; SQLite; an operation log; an off-the-shelf CRDT library (rejected: opaque formats or needless machinery at this scale) |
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
| `just test-deep` | the core's property tests at 10 000 cases (release) |
| `just bench` | time the core against its budgets in a release WASM build (not in `ci`) |
| `just e2e` | build, serve, run the end-to-end tests |
| `just lint` | `cargo fmt --check`, `cargo clippy -- -D warnings` (native and wasm32), Biome, `svelte-check` + `tsc`, `ruff`, and a check that no HTML or code sink (SECURITY.md §6.3) appears in `web/src` |
| `just fmt` | apply rustfmt, Biome and ruff |
| `just gen` | regenerate TypeScript types from Rust |
| `just freeze-fixture` | keep a project of a new version of the formats for the tests (`docs/VERSIONING.md`) |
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
| Core: formats, merge, commands | Unit tests; property tests (join laws, order-independence, never panics, truncation always detected); projects of released versions that must keep opening | `crates/core` |
| Core: taking in another copy | Every kind of change taken in and left out; a simulation of people who work, merge each other's files and decide by chance, and must end up with the same project | `crates/core` |
| Core: importers, exports | Fixture files compared with golden outputs | `crates/core/tests/fixtures` |
| Core: agreement | Published reference values, cross-checked against an independent implementation | `crates/core/tests/fixtures/agreement` |
| Rust ↔ TypeScript types | `just gen` must leave the tree unchanged | CI |
| Web: storage, saving, wrapper | Vitest with fakes and the real WASM core | `web/tests` |
| Accessibility | axe-core on every screen in both themes; by hand with a screen reader (`TESTING.md`) | `e2e/test_accessibility.py` |
| Content-Security-Policy, Trusted Types | Attempts to break the policy in all three browsers | `e2e/test_security.py` |
| Whole app | pytest-playwright on Chromium, Firefox and, with a stand-in for OPFS, WebKit; people exchange `.zip` files between browsers of their own; Safari itself by hand (`TESTING.md`) | `e2e/` |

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
wrote it. The core refuses files from a newer version and projects from before 3.0.

## 11. Extension points

| To add… | Do this | Touches |
|---|---|---|
| a data layout | write an importer module | `crates/core/src/import/` only (`crates/core/ARCHITECTURE.md` §11.4) |
| a way to display a field | write a renderer component | `web/src/lib/renderers/` only (`web/ARCHITECTURE.md` §8.4) |
| a way to walk through data | change what the columns are for, when creating the project or in Project info | no code |
| another place for projects (desktop shell) | replace the modules that keep them | `web/src/lib/storage/` only |

## 12. Key decisions and their consequences

Decisions that are easy to forget the reason for.

- **A coder file holds only its owner's writes.** It keeps files small and authorship
  obvious. The price: a code's name lives only in the files of people who edited it, so
  deleting a coder file can orphan codes (they show as "(unknown code)").
- **Whole-set registers for a unit's codes and for consensus.** A unit's codes are one
  value replaced as a whole. This is simplest to read in the file and guarantees the
  consensus for a unit is always a set somebody actually chose. The price: if one coder
  codes the same unit on two computers, the sets are not combined; they choose one when they merge.
- **Decisions about a merge are changes in one's own file.** There is no list of merges and no
  common ancestor to keep. The price: a decision reaches the others only with the next file, and
  they can decide otherwise in turn.
- **Left out is not deleted.** What somebody leaves out stays in the files, so that it can come back
  and the others can disagree. The price: this is no way to remove a participant's data.
- **"Coded" means codes, or *nothing applies*.** A unit with neither is one the coder has not come to.
  Agreement leaves it out, and says how many there are.
- **Coding independently is a setting, off at first, and no lock.** The core withholds what others
  said about a unit until one has coded it, but the files hold everything.
- **The setup is shared, filters are not.** What the columns are for is a fact about the data,
  the same for everybody. A change to it lives in a coder file and merges like the codebook,
  because `project.json` is written once. What a coder looks at right now (groups picked,
  filters, search, layout) is theirs, so there are no saved views to manage.
- **Node kind is fixed by id.** A code cannot become a group; make a group and move the
  code into it.
- **No undo of single actions.** Code toggles are self-inverse; deletions and merges of codes are
  restorable from the "Deleted / merged" list. What replaces the whole project (merging a file, adding
  units) can be undone, since the project before it is kept.
- **No encryption.** Access control is whatever protects the files.
- **Identity is self-declared.** Anyone with the project can act as anyone.

## 13. Risks and early checks

| Risk | Check | When |
|---|---|---|
| `calamine` or `rust_xlsxwriter` does not build for `wasm32-unknown-unknown` | Spike S1: both work; rust_xlsxwriter needs its `wasm` feature (`crates/core/ARCHITECTURE.md` §16) | M0, done |
| OPFS writes behave differently in WebKit or Firefox | Spike S2: Firefox matches Chromium; Playwright's WebKit has no OPFS (`web/ARCHITECTURE.md` §10), so Safari needs the manual checklist in `TESTING.md` | M0 and M9, done; Safari check open |
| Safari deletes browser-private storage after seven days without use | Documented; warning in the Export dialog; download prompt | M9 |
| Rebuilding the effective state on every change is too slow | Benchmark at 5 coders × 5 000 units | M2 |
| Wrong identity chosen on a shared machine | Picker at every open, name always visible | M3 |
