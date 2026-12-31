# Testing and development

## Development environment

Everything is provided by `flake.nix` (Nix with flakes enabled):
Rust (version pinned in `rust-toolchain.toml`, with the `wasm32-unknown-unknown` target,
clippy and rustfmt), `wasm-bindgen-cli`, Node.js and npm, `just`, Biome, Python with
pytest, pytest-xdist and Playwright (using nixpkgs' Chromium, Firefox and WebKit builds), ruff
and basedpyright. It has shells for Linux (x86-64 and ARM) and macOS (Apple silicon). Only the one
for x86-64 Linux is in use, by CI, too; the others have never been tried.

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
| `just test-deep` | The core's property tests with 10 000 cases each (release build) |
| `just bench` | The core's performance budgets, timed in a release WASM build |
| `just e2e` | `just build`, then the end-to-end tests in Chromium, Firefox and WebKit, up to eight at a time |
| `just lint` | `cargo fmt --check`, clippy (native and wasm32, with every feature), Biome, `svelte-check` + `tsc`, ruff and basedpyright |
| `just fmt` | Apply rustfmt, Biome and ruff fixes |
| `just gen` | Regenerate TypeScript types from Rust into `web/src/lib/core/types.ts` |
| `just freeze-fixture` | Keep a project of a new version of the formats for `compat.rs` (`docs/VERSIONING.md`) |
| `just audit` | Known vulnerabilities in the locked Rust and npm dependencies (needs the network) |
| `just check` | Every check there is, as CI runs them: `lint`, `test`, `test-deep`, the generated-types check, `e2e` (`just ci` is the same) |
| `just clean` | Remove build outputs and `web/node_modules` |

CI (`.github/workflows/ci.yml`) runs `nix develop --command just check` on every pull request and
every push to another branch than `main`, so a green `just check` locally means a green CI run. A push
to `main` is published without it (`deploy.yml`), so run `just check` before pushing there. When a browser test fails in CI, its log has the text of
every page, and the run keeps a picture of the first one for a week, under "Artifacts".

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
BLESS=1 cargo test -p annotation-station-core --test suite import::
git diff crates/core/tests/fixtures
```

Exports work the same way with `--test suite export::`: `crates/core/tests/fixtures/export` has a
project and what it exports to, described in its `README.md`. So does what is read from the frozen
projects of released versions (`--test suite compat::`); these themselves are never changed.

**Property tests** (`proptest`) run 256 cases each by default; `just test-deep` runs
10 000. A failure prints the shrunk input; if shrinking stops early, rerun the one test
with `PROPTEST_MAX_SHRINK_ITERS=100000`.

The session tests (`crates/core/tests/suite/`):

| File | Checks |
|---|---|
| `worked_cases.rs` | Every row of FORMATS §5.8, with real sessions passing their work around |
| `project.rs` | A project is read whole or not at all; a session writes one file |
| `commands.rs` | Each command's preconditions and effects |
| `properties.rs` | Join laws, order independence, tree invariants, truncation, command stamps, "only what you move moves", copying and merging codebooks, nothing withheld is told |
| `export.rs` | Every export against its golden file, the codebook round trip, what a bundle says about itself, crafted bundles |
| `compat.rs` | A project of every version that changed the formats, as that version wrote it, still opens and says the same |
| `robustness.rs` | Every parser (importers, bundles, project, units, coder and codebook files) on arbitrary, damaged and deeply nested input |
| `codebooks.rs` | Several codebooks: copies, switching and what waits for review, locking, what changed, merging |
| `left_out.rs` | Leaving out each kind of work and data, what the list of it says, and bringing it back |
| `adding.rs` | Adding the units of a file: what is new in it, other values, columns that only one side has, files without ids, two people who add the same file |
| `incoming.rs` | Merging another copy, case by case: what is new, taken in and left out, every kind of conflict, codes made twice, locks, two computers of one person, files that are refused |
| `review.rs` | What there is to see of a merge: the counts, the lists, what each copy says of a change, which codes may be the same |
| `simulation.rs` | Several people who work, merge each other's files and decide, all by chance |

`tests/suite/common/mod.rs` has the helpers: a four-unit project, a `Pool` that has everybody's
last file (`sync` gives it mine and gets theirs), `coder(…)` to join as a new coder, and `run(…)`
to execute a command written as JSON. Beside it, `random.rs` makes commands by chance, `merging.rs`
merges, decides by chance and compares what people see, and `pair.rs` has Ana and Bo, whose copies
are changed and merged in the tests of `incoming.rs` and `review.rs`:

```rust
let mut c = Copies::new();                            // both have the codes Joy, Fear and Other
c.act("bo", &edit("$joy", "name", "Delight"));        // `$joy` stands for its id
let taken = c.open("ana", "bo");                      // Ana opens Bo's file to merge it
c.finish("ana", &taken);
```

`c.fill(…)` puts the ids into JSON written this way, and `c.read(…)` puts the names back.

A test of merging that fails says what everybody did up to then. To see how often each kind of
change comes up in the simulation:

```sh
cargo test --release -p annotation-station-core --test suite simulation::statistics -- --ignored --nocapture
```

**Benchmark.** `just bench` builds `crates/bench` for WASM in release mode and times it
under Node against `crates/core/ARCHITECTURE.md` §18; it exits non-zero if a budget is
missed. It is not part of `just check` (shared CI machines time too noisily); run it after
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
| `sinks.test.ts` | That nothing in the web app turns a string into HTML or code (SECURITY.md §6.3) |
| `fakes.test.ts` | That the stand-ins for the browser's storage and locks (`fake-fs.ts`, `browser.ts`) are as strict as browsers are |
| `core-fatal.test.ts` | A real core panic: logged, reported once, every later call refused, and nothing freed any more |
| `storage.test.ts` | `ProjectStore` and what is kept beside a project, against `fake-fs.ts`, an in-memory directory handle; `localStorage` where the browser refuses it |
| `projects.test.ts` | Projects in the browser: adding one, also after an interruption or without space, opening it in one tab at a time, which of a coder's copies it is, what counts as downloaded, removing it |
| `replacing.test.ts` | Replacing a project by what a merge gives: closed after every change to a file, or without space at every write, it is as before or as after. Earlier states, the merge kept for later, and that added units are not downloaded yet |
| `app-session.test.ts` | A session: who begins, what is saved when the page is hidden or left and what is asked about, downloads, and what is remembered if replacing the project fails |
| `saver.test.ts` | When my file is written, with fake timers: delays, changes during a write, failed writes |
| `merge-state.test.ts` | The merge one is at: files let go of once whatever happens, one waiting for another, what is kept but damaged, what counts as decided |
| `walk.test.ts` | Where one is among the units: turning pages while units leave, positions that are gone, searching while one types |
| `import-source.test.ts` | The file units are made from: the last one chosen counts, and is let go of; what is refused before it is read |
| `merge-words.test.ts` | What the merge viewer says of each kind of change, conflict and choice, for changes the core found |
| `renderers.test.ts`, `references.test.ts` | The renderers and their options; what counts as a code named in a text |
| `highlight.test.ts` | Splitting lines as the core does; the highlighter, also when loading it fails |
| `palette.test.ts`, `theme.test.ts` | Colors with enough contrast, whatever ones are chosen; following the system and other tabs, and what is remembered |
| `helpers.test.ts` | The small modules: which browsers can keep projects, words, errors, downloads, the focus, the remembered place |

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
| `ana_and_bo` | Two such browsers, each with a copy of the export fixture, as Ana and as Bo |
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

`e2e/test_projects.py` covers creating a project and saving (what the wizard makes, a second tab,
failing writes), `e2e/test_importers.py` every importer and every kind of option, and
`e2e/test_leaving.py` closing a project or changing the coder at a bad moment. `e2e/helpers.py` has
the steps the tests share, including reading and writing the files of the project that the browser
keeps; those that belong to one screen are in `merge_screen.py`, `compare_screen.py` and
`adding_units.py`. Two coders in one browser take turns (`join_as`, `switch_to`); two people with a
browser each pass `.zip` files (`new_browser`).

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
and shown to the others; and that the unit on the screen stays when one's own change makes it
stop matching (SPEC §4.9), until one moves on.
`crates/core/tests/suite/starting_filters.rs` checks the setup's filters in
`project.json` and coder files, and that one that does not fit the data is refused.

`e2e/test_comments.py` covers comments (SPEC §4.2) with two coders: posting under one's name, a
draft kept while other units are shown, replies (a reply to a reply joins the thread), editing and
deleting only one's own, a deleted comment kept for its replies, and the flag between Previous and
Next. `e2e/test_code_comments.py` covers those on codes and groups (§5.8): beside the units, with a
code that is merged, deleted, copied or locked, and with a merge.
`crates/core/tests/suite/comments.rs` covers the commands, the threads as they are listed, two
copies of one coder's file, and what was said about a code wherever the code goes.

Tests that look at several units start the project in the table layout
(`create_project(..., layout="table")`, the helper's default), since new projects start one
at a time.

`e2e/test_agreement.py` covers Agreement and Summary (SPEC §8–§9). It puts the codings of
the core's agreement fixture into the project as four coders' files and compares
every figure on screen with R's `irr`, and every summary count with a count of the
fixture. When the fixture changes, run `just agreement-reference`: it recomputes
`reference.csv` with R (a separate development shell, not needed for anything else).
`crates/core/tests/fixtures/agreement/README.md` describes the cases and their sources.

`e2e/test_export.py` covers exports and codebook import (SPEC §10). It opens the core's
export fixture, downloads every export through the app and compares it
with the same golden files, compares the agreement and summary CSVs with the figures on
screen, and imports a codebook into a new project.

`e2e/test_project_file.py` covers projects as `.zip` files, projects in the browser and the
home screen: a project passed on to somebody else, saving from the home screen, a folder
zipped by hand, a damaged project and one from a newer version, what Export says about
downloads, the close-tab question, removing a project.

`e2e/test_add_units.py` covers adding units from a file (SPEC §2.7): both questions, undoing it,
and two people who add the same file.

`e2e/test_recheck.py` covers units to look at again (SPEC §4.12): going through them after a new
code, after a merge that changes codes in every way, and after units got other values.
`crates/core/tests/suite/recheck.rs` covers which units these are, for every kind of change.

`e2e/test_independent.py` covers coding independently (SPEC §4.11): what the workspace, Compare, a
merge and the list of what is left out say of others' work before and after one has coded a unit,
and that figures and exports are the same either way. `crates/core/tests/suite/independent.rs`
covers each rule, and property tests that no answer, command or merge tells what is withheld.

`e2e/test_merge.py` covers merging a file (SPEC §3.8–§3.10) with two people who each have a
browser: with two clicks, with conflicts and by keyboard only, left for later, undone and done
again, refused, dropped, without space, and what is written before one merges. The core tests what
comes out for each decision. `e2e/test_study.py` goes through a whole study by three people who only
pass files around, and compares the exports of their three copies.

**WebKit runs on an in-memory stand-in for the private file system** (`e2e/fake_opfs.js`),
because Playwright's Linux WebKit has none. So the suite says nothing about how Safari stores
files; the Safari checklist below does.

`e2e/test_accessibility.py` runs axe-core (WCAG 2.1 A and AA and its best practices) on
every screen and dialog in the light and the dark theme, and covers the settings and every
theme. When you add a screen, add a `check` for it.

`e2e/test_security.py` tries to break the Content-Security-Policy in all three browsers: requests,
images, scripts, frames and forms to another origin (a server that would answer), inline scripts and
handlers, code and HTML from strings. Each attempt must be refused by the directive that is meant to,
and the other origin must hear nothing. Tests marked
`expects_violations` are exempt from `pages_stay_clean`.

`e2e/test_platform.py` does not test the app: it pins browser behavior the design
depends on (`web/ARCHITECTURE.md` §10 and §14.2), so an engine update that breaks an
assumption fails there by name.

### Generated types

`just check` makes the types anew and fails if `web/src/lib/core/types.ts` has others. After changing
a Rust type exported to TypeScript, run `just gen`.

## Adding a test

1. Decide the level: domain logic → Rust; storage, saving or wrapper logic → Vitest;
   anything a user does in the browser → end to end.
2. Put it where the section above says, named after the behavior it checks.
3. Run it alone, watch it fail without the change it covers, then run `just check`.

## Acceptance criteria and their tests

Every criterion of `docs/SPEC.md`, and where it is shown to hold. Core tests are in
`crates/core/tests/suite/`, the others in `e2e/`.

| SPEC | Criterion | Tests |
|---|---|---|
| §2.6 | Importers give exactly the expected units | `import.rs` (golden files) |
| | Every stop names the file, sheet, row or column | `import.rs` (`expected/error.json` of each refused case), unit tests in `src/import/` |
| | Size, unit and other limits | `import.rs`, unit tests in `src/import/` |
| | `project.json` records importer, options, sources | `import.rs`, `test_projects.py` |
| | The project comes with the setup described in the wizard | `import.rs`, `test_projects.py::test_a_project_says_itself_what_its_columns_are_for` |
| §2.7 | A file added again has nothing new | `adding.rs::only_what_is_new_is_added`, `robustness.rs`, `test_add_units.py::test_a_file_with_nothing_new_or_that_cannot_be_read` |
| | Two people who add the same file have each unit once | `adding.rs::two_people_who_add_the_same_file_have_each_unit_once`, `test_add_units.py::test_two_people_add_the_same_file` |
| | Units change only if I say so, and keep their codings | `adding.rs::other_values_are_only_taken_if_one_says_so`, `test_add_units.py::test_what_the_file_says_otherwise_is_asked` |
| | Files without ids | `adding.rs::the_rows_of_a_file_without_ids_are_never_taken_for_others`, `test_add_units.py::test_units_that_are_there_under_another_id_are_asked_about` |
| §3.1 | A `.zip` has everyone's work; figures on the home screen; a project that cannot be opened | `test_project_file.py`, `project.rs`, `export.rs::a_project_folder_zipped_by_hand_is_a_bundle` |
| §3.5 | Files are readable JSON | `test_projects.py::test_create_a_project_from_a_fixture` |
| | No other file is modified or deleted | `test_compare.py::test_the_app_touches_no_file_but_the_current_coders` |
| | A change that cannot be stored | `saver.test.ts`, `test_projects.py::test_changes_that_cannot_be_saved_can_be_downloaded` |
| | A second tab | `projects.test.ts`, `test_projects.py::test_a_project_is_open_in_one_tab_at_a_time` |
| §3.7 | What is left out is nowhere to be seen, and comes back as it was | `left_out.rs`, `properties.rs`, `test_left_out.py` |
| §3.8 | Every kind of change, taken in and left out; conflicts | `incoming.rs` |
| | Taking in everything, or nothing; copies merged in any order agree | `simulation.rs`, `properties.rs` |
| §3.9 | Merged with two clicks | `test_merge.py::test_a_file_without_conflicts_is_merged_with_two_clicks` |
| | Conflicts, decisions and finishing by keyboard | `test_merge.py::test_conflicts_are_settled_and_a_merge_is_finished_by_keyboard` |
| | Every way to decide, one by one and all at once | `test_deciding.py`, `merge-state.test.ts` |
| | Left for later | `test_merge.py::test_a_merge_can_wait_until_later`, `replacing.test.ts` |
| | Undone, and merged with other decisions | `test_merge.py::test_a_merge_can_be_undone_and_done_again_otherwise` |
| | Nothing changes before one confirms | `test_merge.py::test_going_through_a_merge_writes_nothing_of_the_project` |
| §3.10 | Going back gives exactly what was there; a browser closed at any moment | `test_merge.py::test_a_merge_can_be_undone_and_done_again_otherwise`, `replacing.test.ts` |
| §4.7 | Keyboard alone | `test_workspace.py::test_a_unit_can_be_coded_…_by_keyboard` |
| | 200 units, one save | `test_workspace.py::test_applying_a_code_to_200_selected_units_is_one_save` |
| | Nothing applies | `test_workspace.py::test_saying_that_nothing_applies`, `test_compare.py::test_agreeing_that_nothing_applies`, `commands.rs::nothing_applies`, `views.rs::nothing_applies_is_a_coding_like_any_other`, `agreement.rs::nothing_applies_counts_as_no_code`, `summary.rs`, `export.rs` |
| | Others' codings are beside mine; last place | `test_workspace.py::test_other_coders_codes_are_beside_mine`, `test_the_last_place_is_restored` |
| §4.8 | The three walks; every stepper, list and key; next uncoded; the project does not change | `test_groups.py`, `views.rs::walking_group_by_group`, `going_on_by_any_of_the_fields`, `what_is_beside_a_unit_and_what_is_left_to_code` |
| §4.9 | Nothing is skipped under "not coded"; every filter; nothing is saved | `test_filters.py`, `views.rs::every_filter`, `units_on_the_screen_stay_until_one_moves_on` |
| §4.10 | Settings are remembered; every theme is readable, also with any colors | `test_accessibility.py`, `web/tests/palette.test.ts` |
| §4.11 | What is withheld, from what, and until when | `independent.rs`, `properties.rs`, `test_independent.py` |
| §4.12 | Which units are to re-check, and until when | `recheck.rs`, `adding.rs`, `properties.rs`, `test_recheck.py` |
| §5.5 | Every action by mouse and keyboard | `test_workspace.py::test_codebook_actions_by_keyboard_and_mouse`, and the delete and merge tests |
| | Delete and restore return everything | `test_workspace.py::test_deleting_a_group_…` |
| | Merges count everywhere until unmerged | `test_workspace.py::test_merged_codes_…`, `test_merged_groups_…`, `commands.rs`, `agreement.rs`, `views.rs`, `test_agreement.py`, `export.rs` |
| | Concurrent edits | `worked_cases.rs` |
| §5.4 | Filled rows, descriptions | `test_side_by_side.py` |
| §5.6 | Everyone's codes side by side | `test_side_by_side.py` |
| §5.7 | Switching moves codings; deleted codes wait for review; locks; deleting; what changed; merging | `codebooks.rs`, `test_codebooks.py` |
| §5.8 | Comments reach the others, and stay with a code that is copied, deleted or merged | `comments.rs`, `test_code_comments.py` |
| §6.7 | The walks; a shared setup, shuffled order, unknown renderers | `test_workspace.py` (the setup tests), `test_groups.py` |
| | The project's own setup, and changing it | `views.rs::coders_can_change_the_projects_setup`, `test_projects.py` |
| | Codes in the data | `views.rs::a_column_of_codes_is_shown_as_one_more_coder`, `test_filters.py::test_codes_in_the_data_…` |
| | `diff-prev` shows exactly the expected lines | `test_renderers.py::test_diff_prev_…` |
| §7.3 | Consensus never changes codings; "Accept unanimous" is exact; it appears everywhere | `test_compare.py`, `views.rs`, `test_agreement.py`, `export.rs` |
| §8.4 | Published values; scope and coders; merged and deleted codes | `agreement.rs`, `test_agreement.py` |
| | The CSV has the numbers shown | `test_export.py::test_agreement_csv_…` |
| §9 | Manual count; group totals; the CSV | `summary.rs`, `test_agreement.py::test_summary_counts_…`, `properties.rs::no_summary_total_…`, `test_export.py::test_summary_csv_…` |
| §10 | Golden files; codebook round trip; no formula | `export.rs`, `test_export.py` |
| §11 | Create, download, open, remove | `test_project_file.py`; in WebKit with stand-in storage. **Safari itself: not checked** |

## Manual checks

### The whole workflow, by keyboard

Before a release that changes the interface, be three people in three browser profiles, without the
mouse, and once in each theme:

1. Ana creates a project from a table, makes some groups and codes, and exports it. Bo and Cy open the
   file and say who they are.
2. All three code on their own: some units differently, some with **Nothing applies**, with comments
   on units and codes. Two make a code with the same name and describe it differently.
3. Ana merges both files, settles what has to be decided, goes through the units coded differently,
   sets a consensus and re-checks.
4. Ana adds units, has units coded independently from now on, and exports. Bo merges that, codes the
   new units, leaves out one of Ana's codings and sends their file back. Ana does not agree, and
   says why.
5. When everybody has merged the last file, `codes.csv`, `codebook.json` and the agreement CSV are the
   same in all three copies.

Look for a focus that is lost, a key that does nothing, and words that would not tell somebody who was
not there what happened.

Done for 1.0.0 on 2026-12-28 in Chromium on Linux. The keys were sent by a script, and each screen was
looked at in a picture. Nobody has worked with it for real yet.

### Accessibility by hand

The automated rules find only some problems. Before a release that changes the interface:

- Code a few units and merge a file with a screen reader (NVDA with Firefox or Chrome, or VoiceOver
  with Safari). **Not done yet.**
- Look at every screen at 200% zoom on a small screen. For 1.0.0 this was done on 2026-12-28 in
  pictures from Chromium, of a window of 683 × 330 pixels: what a screen of 1366 × 768 has left then.

### Safari checklist (`web/ARCHITECTURE.md` §10)

Needs Safari 26 or newer on a Mac, and the app served over HTTPS or from `localhost`.
**Not done yet.** Record the date, macOS and Safari versions and what you saw in a table
here.

1. **Open a project.** Home → "Open project (.zip)" → choose a project file. It opens.
2. **Code and reload.** Apply a code, wait for "Saved", reload, open the project from
   "Projects in this browser". The code is there, and the Export button has a dot.
3. **Close the tab** right after clicking in it, with changes not downloaded. Safari asks.
4. **Second tab.** Open the app in a second tab and try to open the same project. It is refused
   until the first tab closes the project.
5. **Project file.** Export → "Project". If Safari unpacks it ("Open safe files after
   downloading"), zip the unpacked folder in the Finder. Both files open in another browser.
6. **The Export dialog** warns about seven days without use.
7. **Merge.** Code some units in another browser, with a file from Safari, and merge what comes out
   in Safari. Decide something, choose **Finish later**, reload and open the project: **Merge** goes
   on where you were. Finish it, reload: the other codes are there. **Undo this merge…** takes them
   away again.
8. **Close the tab right after clicking Merge.** The project then opens as it was before the merge or
   as it is after it.
9. **Remove from this browser.** The project is gone after a reload.
10. **Private window**, in Safari and in Firefox. Either everything above works until the
    window closes, or the home screen says the browser cannot keep projects.
