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
| `just e2e` | `just build`, then the end-to-end tests in Chromium, Firefox and WebKit, up to eight at a time |
| `just lint` | `cargo fmt --check`, clippy (native and wasm32), Biome, `svelte-check` + `tsc`, ruff, and the HTML-sink check |
| `just fmt` | Apply rustfmt, Biome and ruff fixes |
| `just gen` | Regenerate TypeScript types from Rust into `web/src/lib/core/types` |
| `just freeze-fixture` | Freeze a project of the current format version, for a release that changes the formats (`docs/VERSIONING.md`) |
| `just audit` | Known vulnerabilities in the locked Rust and npm dependencies (needs the network) |
| `just ci` | What the CI workflow runs: `lint`, `test`, `test-deep`, the generated-types check, `e2e` |
| `just clean` | Remove build outputs and `web/node_modules` |

CI (`.github/workflows/ci.yml`) runs `nix develop --command just ci` on every push and
pull request, so a green `just ci` locally means a green CI run.

A separate workflow (`audit.yml`) runs `just audit`, also every Monday. When it fails,
update the dependency it names (`cargo update -p <crate>`, or the exact version in
`web/package.json` and `npm install`). It fails on withdrawn (yanked) crates too.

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

**Frozen projects.** `crates/core/tests/fixtures/compat/<version>/project/` is a project folder
as that format version wrote it: `1.x` has files of every version before 2.0, `2.0` one made by a
scripted session that uses every part of the formats. **Never edit them**: they stand for the
projects people have on their disks, which every later version must open (`docs/VERSIONING.md`).
`expected/` beside each is what this build makes of it; after an intended change, rewrite it with
`BLESS=1 cargo test -p annotation-station-core --test compat` and read the diff. A release that
changes the formats adds a folder with `just freeze-fixture`; `cargo test` fails until it does.
The browser tests open the same projects (`e2e/test_compatibility.py`).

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
| `robustness.rs` | Every parser (importers, bundles, project, units, coder and codebook files) on arbitrary, damaged and deeply nested input |
| `simulation.rs` | Several devices, random commands and a faulty sync client, until they agree |
| `codebooks.rs` | Several codebooks: copies, switching and what waits for review, locking, what changed, merging |
| `compat.rs` | Every released format version still opens: the frozen projects below |
| `versions.rs` | Versions of every kind of file: the last numbered version reads as 2.0, newer versions are refused whatever they hold, malformed ones are invalid, older files are held to the same rules (also under random changes), each version's own members, losses, the compatibility report, which files are written, bundles and merging across versions |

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
| `trusted-types.test.ts` | The one string the default Trusted Types policy passes |
| `core-fatal.test.ts` | A real core panic: logged, reported once, every later call refused |
| `storage.test.ts` | `DirectoryHandleStore` and `narrow` against `fake-fs.ts`, an in-memory directory handle |
| `working-copy.test.ts` | Projects in the browser: importing joins and never loses, refuses changed project files, completes an interrupted import, locks; the download digests; removal |
| `driver.test.ts` | The sync driver with fake timers: change detection, re-reads, the two-listing rule, save timing, folding in copies, blocked saving, failed writes, permission loss |

Run one file: `cd web && npx vitest run tests/core.test.ts`.

### End to end (pytest-playwright, `e2e/test_*.py`)

The tests drive the production build served by `vite preview`. `just e2e` builds first and
runs up to eight tests at a time (pytest-xdist), all on one server; `pytest e2e` alone reuses
the existing `web/dist` and runs one at a time. Only one run at a time can use a checkout, since
Vite serves it once.

Fixtures (`e2e/conftest.py`):

| Fixture | Gives |
|---|---|
| `page`, `context` | pytest-playwright's page and browser context |
| `app_url` | URL of the served app (one server per run) |
| `new_browser` | Makes a page in a browser of its own, for somebody else who takes part. Files pass between the two as downloads |
| `core_version` | The workspace version from `Cargo.toml` |
| `storage` | Automatic. Lets the browser keep projects: a stand-in for private storage in WebKit, nothing in the others. Tests about the browser's own storage are marked `real_storage` |
| `pages_stay_clean` | Automatic. Fails the test if any page of its context logs a console error, throws, violates the Content-Security-Policy, or requests another origin |

Every test runs in all three browsers. Restrict a test with
`@pytest.mark.only_browser("chromium")` or `@pytest.mark.skip_browser("webkit",
reason=...)`, always with a reason when skipping.

- Run one browser: `just e2e -k chromium` (or `pytest e2e -k chromium` without rebuilding).
- Run one test: `pytest e2e -k test_shows_core_version`.
- Watch it: `pytest e2e --headed --slowmo 500 -k …`; step through it with `PWDEBUG=1`.

WebKit draws with OpenGL. `flake.nix` names a software driver for it (`E2E_EGL_DRIVER`), because
the machine's own may be built for other packages than these: WebKit's page process then dies at
the start, and Playwright waits for it for good. For the same reason a test that takes ten
minutes ends its process and is reported by name.

`e2e/test_projects.py` covers files and sessions (creating, opening, damaged files, a second
tab, failing writes); `e2e/helpers.py` has the steps the tests share, including reading and
writing the files of the project that the browser keeps. Two coders in one browser take turns
(`join_as`, `switch_to`); two people with a browser each pass `.zip` files (`new_browser`).

`e2e/test_workspace.py` covers the workspace (SPEC §4–§6: keyboard coding, bulk apply,
search, the codebook panel by mouse and keyboard, delete/restore and merge/unmerge with
two coders, the shared setup and its editor). `e2e/test_groups.py` walks through groups, and
`e2e/test_filters.py` covers the filter menu and codes in the data. The first uses
`e2e/fixtures/responses.csv`: 240 answers, 40 participants × 6 questions, with
timestamps that are out of order for some participants.

`e2e/test_renderers.py` covers the `code` and `diff-prev` renderers on
`e2e/fixtures/snapshots.csv` (three students' Python snapshots, rows out of time order,
one saved with Windows line endings): the exact added and removed lines of every diff,
syntax colors only when a language is chosen, values over the diff and highlighting
limits, and, from the network log, that a project without code renderers never downloads
Shiki. The expected diffs are written out by hand in the test; when changing the fixture,
change them too.

`e2e/test_codebooks.py` covers several codebooks (SPEC §5.7): a copy edited, switched to and
reviewed where a code went away, locking, what changed, and merging two copies with a conflict.

`e2e/test_compare.py` covers Compare and the consensus (SPEC §7) with two coders on
`responses.csv`: scopes, disagreements, setting, editing and clearing a consensus,
"Accept unanimous", and that none of it changes the codings in anyone's coder
file.

`e2e/test_code_references.py` covers codes named as `[[name]]` (SPEC §4.2) on
`e2e/fixtures/notes.csv`: drawn only once the code exists, in its chip's color, beside search
marks, in a comment while it is written and once posted; and the Previous and Next buttons of
the one-at-a-time layout. `web/tests/references.test.ts` covers what counts as a reference.

`e2e/test_starting_filters.py` covers the filters and layout a setup says everybody starts
with (SPEC §6.1) and the flag: a project set to start one at a time with the disagreements
shows just those to whoever opens it next, the filter comes off with "×", and a flag is saved
and shown to the others; and that the unit on the screen stays when one's own change or a
teammate's makes it, or units before it, stop matching (SPEC §4.9), until one moves on.
`crates/core/tests/starting_filters.rs` checks the setup's filters in
`project.json` and coder files, and that one that does not fit the data is refused.

`e2e/test_comments.py` covers comments (SPEC §4.2) with two coders: posting under one's name,
a draft kept while other units are shown, replies (a reply to a reply joins the thread),
editing and deleting only one's own, a deleted comment kept for its replies, and the flag
between Previous and Next. `crates/core/tests/comments.rs` covers the commands, the threads
the page query lists, two copies of one coder's file, and notes of version 4 files read as
comments.

Tests that look at several units start the project in the table layout
(`create_project(..., layout="table")`, the helper's default), since new projects start one
at a time.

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

`e2e/test_project_file.py` covers projects as `.zip` files, projects in the browser and the
home screen: two coders passing a file back and forth, saving from the home screen, a folder
zipped by hand, a damaged project, an older file, what Export says about downloads, the
close-tab question, removing a project.

**WebKit runs on an in-memory stand-in for the private file system** (`e2e/fake_opfs.js`),
because Playwright's Linux WebKit has none. So the suite says nothing about how Safari stores
files; the Safari checklist below does.

`e2e/test_accessibility.py` runs axe-core (WCAG 2.1 A and AA and its best practices) on
every screen and dialog in the light and the dark theme, checks that the "Saving is blocked"
message keeps the keyboard focus, and covers the settings and every theme. When you add a screen, add a
`check` for it.

`e2e/test_security.py` tries to break the Content-Security-Policy in all three browsers: a
request elsewhere, inline scripts and handlers, HTML from strings. Tests marked
`expects_violations` are exempt from `pages_stay_clean`.

`e2e/test_platform.py` does not test the app: it pins browser behavior the design
depends on (spikes S2 and S3 in `web/ARCHITECTURE.md` §10 and §14.2), so an engine update that breaks an
assumption fails there by name.

### Generated types

`just ci` runs `just gen` and fails if `web/src/lib/core/types` changed. After changing a
Rust type exported to TypeScript, run `just gen` and commit the result.

## Adding a test

1. Decide the level: domain logic → Rust; storage, driver or wrapper logic → Vitest;
   anything a user does in the browser → end to end.
2. Put it where the section above says, named after the behavior it checks.
3. Run it alone, watch it fail without the change it covers, then run `just ci`.

## Acceptance criteria and their tests

Every criterion of `docs/SPEC.md`, and where it is shown to hold. Core tests are in
`crates/core/tests/`, the others in `e2e/`.

| SPEC | Criterion | Tests |
|---|---|---|
| §2.6 | Importers give exactly the expected units | `import.rs` (golden files) |
| | Every stop names the file, sheet, row or column | `import.rs` (`expected/error.json` of each refused case), unit tests in `src/import/` |
| | Size, unit and other limits | `import.rs`, unit tests in `src/import/` |
| | `project.json` records importer, options, sources | `import.rs`, `test_projects.py` |
| | The project comes with the setup described in the wizard | `import.rs`, `test_projects.py::test_a_project_says_itself_what_its_columns_are_for` |
| §3.6 | Two coders see each other within 10 s; a hand-copied file has the same effect | `driver.test.ts`, `simulation.rs` |
| | Files are readable JSON | `test_projects.py::test_create_a_project_from_a_fixture` |
| | Truncated teammate's file; truncated own file | `driver.test.ts`, `simulation.rs` |
| | No other file is modified or deleted | `test_compare.py::test_the_app_touches_no_file_but_the_current_coders` |
| §3.7 | What is merged, every reason for refusing, the same result in either order | `combine.rs`, `properties.rs::merging_two_copies_…`, `test_merge.py` |
| §4.7 | Keyboard alone | `test_workspace.py::test_a_unit_can_be_coded_…_by_keyboard` |
| | 200 units, one save | `test_workspace.py::test_applying_a_code_to_200_selected_units_is_one_save` |
| | Others' chips update; last place | `test_workspace.py::test_other_coders_codes_are_beside_mine`, `test_the_last_place_is_restored` |
| §4.8 | The three walks; every stepper, list and key; next uncoded; the project does not change | `test_groups.py`, `views.rs::walking_group_by_group`, `going_on_by_any_of_the_fields`, `what_is_beside_a_unit_and_what_is_left_to_code` |
| §4.9 | Nothing is skipped under "no codes"; every filter; nothing is saved | `test_filters.py`, `views.rs::every_filter`, `units_on_the_screen_stay_until_one_moves_on` |
| §4.10 | Settings are remembered; every theme is readable, also with any colors | `test_accessibility.py`, `web/tests/palette.test.ts` |
| §5.5 | Every action by mouse and keyboard | `test_workspace.py::test_codebook_actions_by_keyboard_and_mouse`, and the delete and merge tests |
| | Delete and restore return everything | `test_workspace.py::test_deleting_a_group_…` |
| | Merges count everywhere until unmerged | `test_workspace.py::test_merged_codes_…`, `agreement.rs`, `views.rs`, `test_agreement.py`, `export.rs` |
| | Concurrent edits | `worked_cases.rs`, `simulation.rs` |
| §5.4 | Filled rows, descriptions | `test_side_by_side.py` |
| §5.6 | Everyone's codes side by side | `test_side_by_side.py` |
| §5.7 | Switching moves codings; deleted codes wait for review; locks; what changed; merging | `codebooks.rs`, `test_codebooks.py` |
| §6.7 | The walks; a shared setup, shuffled order, unknown renderers | `test_workspace.py` (the setup tests), `test_groups.py` |
| | The project's own setup, and changing it | `views.rs::coders_can_change_the_projects_setup`, `test_projects.py` |
| | Codes in the data | `views.rs::a_column_of_codes_is_shown_as_one_more_coder`, `test_filters.py::test_codes_in_the_data_…` |
| | `diff-prev` shows exactly the expected lines | `test_renderers.py::test_diff_prev_…` |
| §7.3 | Consensus never changes codings; "Accept unanimous" is exact; it appears everywhere | `test_compare.py`, `views.rs`, `test_agreement.py`, `export.rs` |
| §8.4 | Published values; scope and coders; merged and deleted codes | `agreement.rs`, `test_agreement.py` |
| | The CSV has the numbers shown | `test_export.py::test_agreement_csv_…` |
| §9 | Manual count; group totals; the CSV | `summary.rs`, `test_agreement.py::test_summary_counts_…`, `properties.rs::no_summary_total_…`, `test_export.py::test_summary_csv_…` |
| §10 | Golden files; codebook round trip; no formula | `export.rs`, `test_export.py` |
| §3.1 | Back and forth as a file; figures on the home screen; a damaged project | `test_project_file.py`, `export.rs::a_project_folder_zipped_by_hand_is_a_bundle` |
| §11 | Bundle, download, an older file | `test_project_file.py`; in WebKit with stand-in storage. **Safari itself: not checked** |

## Manual checks

Real disks and sync clients cannot be automated, and the end-to-end tests only use projects
kept in the browser. These checks need a person, Chrome or Edge on a desktop, and
`just build && cd web && npx vite preview`.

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
   under "Project folders". Note whether the browser asks again, and that it opens.
8. **Removable drive.** With the project on a USB stick, unplug it while the project is
   open. Note what the app shows. Plug it back in; note whether **Reconnect** or a
   restart is needed.
9. **Two windows on one disk.** Open the project in two windows as two coders. A new
   coder in one appears in the other within 10 seconds.

### Findings

| Date | OS / browser | Step | Observation |
|---|---|---|---|
| — | — | — | Not run yet. |

### Accessibility by hand

The automated rules find only some problems. Before a release that changes the interface,
code a few units with a screen reader (NVDA with Firefox or Chrome, or VoiceOver with Safari)
and at 200% zoom. **Not done yet.**

### Safari checklist (`web/ARCHITECTURE.md` §10)

Needs Safari 26 or newer on a Mac, and the app served over HTTPS or from `localhost`.
**Not done yet.** Record the date, macOS and Safari versions and what you saw in a table
here.

1. **Open a folder.** Home → "Open project folder" → choose a project folder. It opens, and
   the files in the folder are unchanged.
2. **Code and reload.** Apply a code, wait for "Saved", reload, open the project from
   "Projects in this browser". The code is there, and the Export button has a dot.
3. **Close the tab** right after clicking in it, with changes not downloaded. Safari asks.
4. **Export → My coder file.** The name is `<coder id>.json` (not `.json.txt`, not opened in
   a tab). Put it into `coders/`; a teammate in Chrome or Edge sees the codes.
5. **Project file.** Export → "Project". If Safari unpacks it ("Open safe files after
   downloading"), the unpacked folder opens with "Open project folder". Open the `.zip`
   itself with "Open project (.zip)" too.
6. **Older folder.** Import the folder as it was before step 2. Nothing is lost.
7. **The Export dialog** warns about seven days without use.
8. **Remove from this browser.** The project is gone after a reload.
9. **Private window**, in Safari and in Firefox. Either everything above works until the
   window closes, or the home screen says the browser cannot keep projects.
