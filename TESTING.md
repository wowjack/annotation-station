# Testing and development

## Development environment

Everything is provided by `flake.nix` (Nix with flakes enabled; `x86_64-linux`):
Rust (version pinned in `rust-toolchain.toml`, with the `wasm32-unknown-unknown` target,
clippy and rustfmt), `wasm-bindgen-cli`, Node.js and npm, `just`, Biome, Python with
pytest and Playwright (using nixpkgs' Chromium, Firefox and WebKit builds) and ruff.

```sh
direnv allow        # once; afterwards the shell is entered on `cd`
# or
nix develop         # enter the shell by hand
```

The first entry downloads the toolchain. Web dependencies are installed from
`web/package-lock.json` by the `just` recipes that need them (`npm ci`, re-run only when
the lockfile changes). Rust crates are fetched by Cargo from `Cargo.lock`.

Start the app with `just dev`, then open <http://localhost:5173/annotation-station/>.

## Commands

| Command | Does |
|---|---|
| `just dev` | Build the WASM module (debug) and start the Vite dev server |
| `just build` | Release WASM module and production web build into `web/dist` |
| `just test` | Rust tests (`cargo test`) and Vitest |
| `just test-deep` | The core's property tests and simulation with 10 000 cases each (release build) |
| `just bench` | The core's performance budgets, timed in a release WASM build |
| `just e2e` | `just build`, then the end-to-end tests in Chromium, Firefox and WebKit |
| `just lint` | `cargo fmt --check`, clippy (native and wasm32), Biome, `svelte-check` + `tsc`, ruff, and the HTML-sink check |
| `just fmt` | Apply rustfmt, Biome and ruff fixes |
| `just gen` | Regenerate TypeScript types from Rust into `web/src/lib/core/types` |
| `just ci` | Everything CI runs: `lint`, `test`, `test-deep`, the generated-types check, `e2e` |
| `just clean` | Remove build outputs and `web/node_modules` |

CI (`.github/workflows/ci.yml`) runs `nix develop --command just ci` on every push and
pull request, so a green `just ci` locally means a green CI run.

## Kinds of tests

### Rust (`cargo test`)

The core is tested natively; no browser is involved.

- **Unit tests** go beside the code, in a `#[cfg(test)] mod tests` at the bottom of the
  module they test.
- **Integration tests, fixtures and golden files** go under `crates/core/tests/`
  (`crates/core/ARCHITECTURE.md` §17 lists what belongs there).
- `unwrap`, `expect`, `panic!` and indexing are denied by clippy in library code
  (`Cargo.toml`, `[workspace.lints]`) and allowed in tests (`clippy.toml`).

Run one test: `cargo test -p annotation-station-core <name>`.

**Golden files.** Importer cases live in `crates/core/tests/fixtures/import/<case>/`: a
`case.json` (importer and options), the source file (for `.xlsx`, a readable JSON
description from which the test builds the workbook), and `expected/` with the outputs
the import must produce byte for byte, or the error it must stop with. After an
intended change of behavior, regenerate them and read the diff before committing:

```sh
BLESS=1 cargo test -p annotation-station-core --test import
git diff crates/core/tests/fixtures
```

Exports work the same way with `--test export`: `crates/core/tests/fixtures/export` has a
project folder and what it exports to, described in its `README.md`.

**Property tests** (`proptest`) run 256 cases each by default; `just test-deep` runs
10 000. A failure prints the shrunk input; if shrinking stops early, rerun the one test
with `PROPTEST_MAX_SHRINK_ITERS=100000`.

The session tests (`crates/core/tests/`):

| File | Checks |
|---|---|
| `worked_cases.rs` | Every row of FORMATS §5.8 and the writing rules of §6, with real sessions sharing a folder |
| `commands.rs` | Each command's preconditions and effects |
| `properties.rs` | Join laws, order independence, tree invariants, truncation, command stamps, "only what you move moves" |
| `export.rs` | Every export against its golden file, the codebook round trip, crafted bundles |
| `robustness.rs` | Importers and bundle reading on arbitrary and damaged files |
| `simulation.rs` | Several devices, random commands and a faulty sync client, until they agree |

`tests/common/mod.rs` has the helpers: a four-unit project, a `Folder` with a `sync`
that does one driver cycle, `coder(…)` to join as a new coder, and `run(…)` to execute
a command written as JSON.

**Benchmark.** `just bench` builds `crates/bench` for WASM in release mode and times it
under Node against `crates/core/ARCHITECTURE.md` §18; it exits non-zero if a budget is
missed. It is not part of `just ci` (shared CI machines time too noisily); run it after
changing the merge, the session or the coder file writer, and record the results there.

### Web (Vitest, `web/tests/*.test.ts`)

Vitest runs in Node against the real WASM core, which tests load with `loadCore()` from
`web/tests/wasm.ts`. The WASM module must have been built: `just test` does that; when
running Vitest by hand, run `just test` once first. Debug builds of the module include
`panicForTest` (cargo feature `test-hooks`), which `core-fatal.test.ts` uses to check how a
core panic is handled; release builds never include it.

| File | Checks |
|---|---|
| `core.test.ts` | The wrapper: a full import → create → open → command round trip, error conversion |
| `core-fatal.test.ts` | A real core panic: logged, reported once, every later call refused |
| `storage.test.ts` | `DirectoryHandleStore` and `narrow` against `fake-fs.ts`, an in-memory directory handle |
| `working-copy.test.ts` | Firefox/Safari mode: importing joins and never loses, refuses changed project files, completes an interrupted import, locks; the download digests; removal |
| `driver.test.ts` | The sync driver with fake timers: change detection, re-reads, the two-listing rule, save timing, folding in copies, blocked saving, failed writes, permission loss |

Run one file: `cd web && npx vitest run tests/core.test.ts`.

### End to end (pytest-playwright, `e2e/test_*.py`)

The tests drive the production build served by `vite preview`. `just e2e` builds first;
`pytest e2e` alone reuses the existing `web/dist`.

Fixtures (`e2e/conftest.py`):

| Fixture | Gives |
|---|---|
| `page`, `context` | pytest-playwright's page and browser context |
| `app_url` | URL of the served app (one server per test session) |
| `core_version` | The workspace version from `Cargo.toml` |
| `fake_folder` | Makes `window.showDirectoryPicker` return a directory in the origin-private file system, shared by every page of the context: two pages are two coders on one folder |
| `working_copies` | Lets Firefox/Safari mode run: nothing in Firefox, the stand-in for private storage in WebKit |
| `pages_stay_clean` | Automatic. Fails the test if any page of its context logs a console error, throws, violates the Content-Security-Policy, or requests another origin |

Every test runs in all three browsers. Restrict a test with
`@pytest.mark.only_browser("chromium")` or `@pytest.mark.skip_browser("webkit",
reason=...)`, always with a reason when skipping.

- Run one browser: `just e2e -k chromium` (or `pytest e2e -k chromium` without rebuilding).
- Run one test: `pytest e2e -k test_shows_core_version`.
- Watch it: add `--headed --slowmo 500`; step through it with `PWDEBUG=1`.

`e2e/test_projects.py` covers files and sessions (creating, opening, two coders, damaged
files, a second tab, failing writes); `e2e/helpers.py` has the steps they share, including
reading and writing files in the fake folder as another program would, and `sync_now`,
which triggers a sync cycle the way regaining focus does.

`e2e/test_workspace.py` covers the workspace (SPEC §4–§6: keyboard coding, bulk apply,
search, the codebook panel by mouse and keyboard, delete/restore and merge/unmerge with
two coders, the view editor, shared and shuffled views). It uses
`e2e/fixtures/responses.csv`: 240 answers, 40 participants × 6 questions, with
timestamps that are out of order for some participants.

`e2e/test_renderers.py` covers the `code` and `diff-prev` renderers on
`e2e/fixtures/snapshots.csv` (three students' Python snapshots, rows out of time order,
one saved with Windows line endings): the exact added and removed lines of every diff,
syntax colors only when a language is chosen, values over the diff and highlighting
limits, and, from the network log, that a project without code renderers never downloads
Shiki. The expected diffs are written out by hand in the test; when changing the fixture,
change them too.

`e2e/test_compare.py` covers Compare and the consensus (SPEC §7) with two coders on
`responses.csv`: scopes, disagreements, setting, editing and clearing a consensus,
"Accept unanimous", and that none of it changes the codings in anyone's coder
file.

`e2e/test_agreement.py` covers Agreement and Summary (SPEC §8–§9). It puts the codings of
the core's agreement fixture into the project folder as four coders' files and compares
every figure on screen with R's `irr`, and every summary count with a count of the
fixture. When the fixture changes, run `just agreement-reference`: it recomputes
`reference.csv` with R (a separate development shell, not needed for anything else).
`crates/core/tests/fixtures/agreement/README.md` describes the cases and their sources.

`e2e/test_export.py` covers exports and codebook import (SPEC §10). It opens the core's
export fixture as a project folder, downloads every export through the app and compares it
with the same golden files, compares the agreement and summary CSVs with the figures on
screen, and imports a codebook into a new project.

`e2e/test_browser_mode.py` covers Firefox/Safari mode (SPEC §11) in Firefox and WebKit:
opening a folder and a bundle, coding, putting the downloaded coder file into a folder-mode
project, importing an older folder, the banner, the close-tab question, creating and
removing a project. **In WebKit it runs on an in-memory stand-in for the private file
system** (`e2e/fake_opfs.js`, installed by the `working_copies` fixture), because
Playwright's Linux WebKit has none. So the suite says nothing about how Safari stores
files; the Safari checklist below does.

`e2e/test_platform.py` does not test the app: it pins browser behavior the design
depends on (spikes S2 and S3 in `docs/ROADMAP.md`), so an engine update that breaks an
assumption fails there by name.

### Generated types

`just ci` runs `just gen` and fails if `web/src/lib/core/types` changed. After changing a
Rust type exported to TypeScript, run `just gen` and commit the result.

## Adding a test

1. Decide the level: domain logic → Rust; storage, driver or wrapper logic → Vitest;
   anything a user does in the browser → end to end.
2. Put it where the section above says, named after the behavior it checks.
3. Run it alone, watch it fail without the change it covers, then run `just ci`.

## Manual checks

Real disks and sync clients cannot be automated: the end-to-end tests replace the folder
picker with a folder inside the browser (`e2e/conftest.py`). These checks need a person,
Chrome or Edge on a desktop, and `just build && cd web && npx vite preview`.

### Real-disk checklist (`web/ARCHITECTURE.md` §4.2, §14.3)

Run it on a local disk, and again on each kind of drive the lab uses. Record what you
see in the findings table below, with the date, operating system and browser version.

1. **Create.** New project → choose an empty folder on the disk → import
   `e2e/fixtures/reflections.csv` → create. Check in the file manager: `project.json`,
   `data/units.json`, `coders/<you>.json`, all readable JSON.
2. **Swap file.** While the app is open, watch `coders/` in a terminal
   (`ls -la coders` repeatedly, or `watch -n 0.2 ls -la coders`) and make the app save
   (Switch coder, or join as a second coder in another window). Note the name of any
   temporary file that appears (expected: `<you>.json.crswap`) and that it disappears.
3. **Crash during a save.** Make the app save and kill the browser process at once
   (`kill -9`). Restart. Note whether a swap file is left behind; reopen the project and
   check that it opens, that the leftover is not listed as a coder file, and that the
   next save succeeds.
4. **Locked file** (Windows) or **read-only file** (macOS/Linux: `chmod a-w coders/<you>.json`).
   Make the app save. Note the error name in the "Not saved" banner. Undo the lock; the
   banner clears within a few seconds.
5. **Full disk.** On a small removable drive or disk image, fill it up, then make the app
   save. Note the error name. Free space; the banner clears.
6. **Revoked permission.** In the site settings, remove the folder permission while the
   project is open, then make the app save. Expected: "Not saved" with **Reconnect**;
   pressing it asks for permission and the banner clears.
7. **Permission across restarts.** Close the browser, reopen the app, click the project
   under "Recent projects". Note whether the browser asks again, and that it opens.
8. **Removable drive.** With the project on a USB stick, unplug it while the project is
   open. Note what the app shows. Plug it back in; note whether **Reconnect** or a
   restart is needed.
9. **Two windows on one disk.** Open the project in two windows as two coders. A new
   coder in one appears in the other within 10 seconds.

### Findings

| Date | OS / browser | Step | Observation |
|---|---|---|---|
| — | — | — | Not run yet (see `docs/ROADMAP.md`, M3 open problems). |

### Safari checklist (`web/ARCHITECTURE.md` §10)

Needs Safari 26 or newer on a Mac, and the app served over HTTPS or from `localhost`.
**Not done yet.** Record the date, macOS and Safari versions and what you saw in a table
here.

1. **Open a folder.** Home → "Open project folder" → choose a project folder. It opens, and
   the files in the folder are unchanged.
2. **Code and reload.** Apply a code, wait for "Saved", reload, open the project from
   "Projects in this browser". The code is there, and the banner says it is not downloaded.
3. **Close the tab** right after clicking in it, with changes not downloaded. Safari asks.
4. **Download my coder file.** The name is `<coder id>.json` (not `.json.txt`, not opened in
   a tab). Put it into `coders/`; a teammate in Chrome or Edge sees the codes.
5. **Bundle.** "Download project". If Safari unpacks it ("Open safe files after
   downloading"), the unpacked folder opens with "Open project folder". Open the `.zip`
   itself with "Open project bundle" too.
6. **Older folder.** Import the folder as it was before step 2. Nothing is lost.
7. **The banner** warns about seven days without use.
8. **Remove from this browser.** The project is gone after a reload.
9. **Private window**, in Safari and in Firefox. Either everything above works until the
   window closes, or the home screen says the browser cannot keep projects.
