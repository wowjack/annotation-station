# Roadmap

> **Status:** version 1.0.0: M0–M10 are implemented. What is still open is listed once, under
> [M10](#m10--hardening-and-release); the open problems of earlier milestones are kept as
> written then, with a note where they were resolved.

Version 1 is built in eleven milestones. Each lists what it delivers, how we know it is
done (**exit check**), and which parts of the documents it implements. A milestone is
not done until its exit check passes in CI (`just ci`) and nothing it left unfinished is
hidden: open problems are written into this file.

Order matters: M0–M3 prove the risky parts (toolchain, merge, real files) before any
substantial UI exists.

## M0 — Foundations and spikes

**Delivers**

- `flake.nix`: pinned Rust with the `wasm32-unknown-unknown` target, clippy, rustfmt;
  `wasm-bindgen-cli` matching `Cargo.lock`; Node + npm; `just`; Python with
  `pytest-playwright` and nixpkgs' browsers; `ruff`.
- Cargo workspace: `crates/core` (exports a version string) and `crates/wasm`.
- `web/`: Vite + Svelte 5 + TypeScript + Tailwind v4 + shadcn-svelte, showing the core's
  version string obtained through WASM.
- `justfile` with `dev build test e2e lint gen ci clean`.
- `TESTING.md`: how to start the environment, run each kind of test, add a test.
- GitHub Actions: CI, and deployment of `web/dist` to GitHub Pages from `main`.

**Spikes** (each outcome is recorded in the architecture section it affects)

| # | Question | Fallback if the answer is no |
|---|---|---|
| S1 | Do `calamine` (reading from memory) and `rust_xlsxwriter` (`save_to_buffer`) build and run for `wasm32-unknown-unknown`? | A minimal XLSX reader and/or writer inside the core over `zip` and `quick-xml` (shared strings, inline strings, numbers, dates) |
| S2 | Do OPFS `createWritable` writes and directory file inputs work identically in Playwright's Firefox and WebKit? | OPFS writes from a worker with `createSyncAccessHandle`; open-from-bundle only where directory inputs fail |
| S3 | Can a Playwright init script replace `showDirectoryPicker` with an OPFS directory shared by two pages? | A build flag that swaps the picker in end-to-end builds only |
| S4 | Does Biome format and lint Svelte 5 `.svelte` files acceptably? | Prettier + ESLint with their Svelte plugins |
| S5 | Does the Content-Security-Policy in `SECURITY.md` hold with Tailwind and shadcn-svelte (no violations in the console)? | Record the single relaxation needed and why |

**Exit check**: `just ci` passes locally and in CI; the deployed page shows the core
version; all five spike outcomes are written down.

**Outcome** (2026-12-04)

Everything listed under *Delivers* exists. `just ci` passes locally, including in a fresh
clone of the branch. **Not yet verified:** the CI run on GitHub and the deployed page;
both happen on the first push (deployment also needs Settings → Pages → Source: GitHub
Actions).

| # | Answer | Recorded in |
|---|---|---|
| S1 | **Yes**, with conditions: rust_xlsxwriter needs its `wasm` feature on wasm32 (otherwise `Workbook::new()` panics reading the clock) and the export must set the creation time explicitly to be deterministic. The two crates add about 1.2 MB to the WASM module. | `crates/core/ARCHITECTURE.md` §13, §16 |
| S2 | **Firefox: yes**, OPFS writes behave as in Chromium (old content until `close()`, none after `abort()`). **WebKit: no**: Playwright's Linux WebKit has no OPFS at all, so the worker fallback does not apply either. Directory inputs work in all three. | `web/ARCHITECTURE.md` §10 |
| S3 | **Yes.** Two pages of one context share the replaced picker's directory; `queryPermission` answers `granted`. | `web/ARCHITECTURE.md` §14.2 |
| S4 | **Yes**, with Biome's experimental full Svelte support and one rule turned off for `.svelte` files. | `ARCHITECTURE.md` §8 |
| S5 | **Yes, with `'unsafe-inline'` for styles**: zero violations in all three browsers with the full expected component set in a production build, and none in the dev server (Chromium, initial load). Without it, bits-ui's Command (a static `style` attribute) and paneforge (a `<style>` element while dragging) violate `style-src`. A hash-based policy was tested and rejected as brittle across library upgrades. | `SECURITY.md` §6.1 |

**Open problems**

1. **Safari coverage.** Moved to M9's open problems.
2. **Private-window behavior** cannot be reproduced under Playwright; it is step 9 of the
   Safari checklist in `TESTING.md`.
3. **Panic hook.** `crates/wasm` does not install the `console.error` panic hook of
   `crates/core/ARCHITECTURE.md` §15 yet: nothing exported in M0 can panic. It is added,
   with a test, together with the first fallible export. *(Done in M3.)*
4. **Biome's Svelte support is experimental** (S4). If an update regresses it, the
   fallback is Prettier + ESLint with their Svelte plugins.
5. `flake.nix` defines the development shell for `x86_64-linux` only (unchanged from
   before M0).
6. Requirement 9 of `SECURITY.md` §6 (Trusted Types) was not evaluated in M0; it stays
   with the M10 security pass. *(Enforced since M10.)*

## M1 — Import

**Delivers**: ids and model; `project.json` and `data/units.json` formats; the tabular
reader; `long-table`, `wide-table`, `sheet-per-group`; the import job (options, preview,
create project).

**Exit check**: every fixture imports to its golden `units.json`, including: BOM, quoted
line breaks, empty and repeated headers, empty rows, duplicate ids (rejected),
survey-export style extra header rows, mismatched sheets (rejected), non-UTF-8 CSV
(rejected), size and unit limits (rejected).

**Implements**: `SPEC.md` §2 · `FORMATS.md` §1–§3 · `crates/core/ARCHITECTURE.md` §11.

**Outcome** (2026-12-04)

Delivered as listed, in the core. `just ci` passes locally; the CI run waits for a push.
25 fixture cases (`crates/core/tests/fixtures/import/`) cover every item of the exit
check: BOM, quoted line breaks (CRLF kept inside values), empty and repeated headers,
blank and whitespace-only rows, duplicate ids, a Qualtrics-style export with label and
import-id rows, mismatched sheets, non-UTF-8 CSV, and the cell types of an XLSX (error
cells, which the fixture builder cannot write, are covered by unit tests). The size and
unit limits are tested in code rather than fixtures. Each case also pins
the generated options form and the full `project.json`. Property tests (checked once at
10 000 cases) feed arbitrary, near-CSV, mutated and truncated input with random options
through every importer without a panic.

Decisions taken with the project owner and written into `SPEC.md` §2 and
`FORMATS.md` §1.6–§3: one source file per importer; whitespace-only cells are empty;
`import.options` records defaults; ISO 8601 dates with `T`. Taken in implementation and
documented there: header names are trimmed and repeated ones get the first free `_n`;
CSV rows are numbered as a spreadsheet numbers them; a row whose id cells are all empty
stops the import; an import with no units stops; project names are 1–200 characters.

**New limits** (`FORMATS.md` §1.6), added because the existing ones did not bound
memory: tables of at most 1 048 576 × 16 384 cells and 10 000 000 cells per source file,
and at most 10 000 000 values (units × fields) per project. Without the last, a 40 KB
file with a 16 384-column header and 20 000 short rows would expand to billions of
empty values.

**Open problems**

1. A crafted `.xlsx` can still exhaust memory while calamine inflates it
   (`SECURITY.md` T1, accepted).
2. The WASM bindings for importing (`crates/core/ARCHITECTURE.md` §5.3) are not written
   yet; they come with the new-project screen in M3, together with the panic hook
   (M0 open problem 3). *(Done in M3.)*
3. Every `ImportJob` call re-reads the source file. If the options form feels slow on
   large workbooks in M3, cache the parsed tables in the job.

## M2 — State and merge

**Delivers**: coder file (strict parser, canonical writer, join); effective state;
`Session` with identity, all commands, save plan; `Project`, `Codebook`, `Views`
queries; property tests; multi-replica simulation; benchmark.

**Exit check**: property tests and the simulation pass under at least 10 000 generated
cases each; every row of `FORMATS.md` §5.8 has a test; the performance budgets in
`crates/core/ARCHITECTURE.md` §18 are met in a release WASM build, or the decision to
move the core into a worker is recorded.

**Implements**: `FORMATS.md` §1, §4–§6 · `crates/core/ARCHITECTURE.md` §4–§8.

**Outcome** (2026-12-04)

Delivered in the core: coder files (strict parser with every rule of FORMATS §4.4,
canonical writer reproducing the §4.1 example byte for byte, join), the effective state,
`Session` (files, identity, stamp clock, save plan, revision), the commands and the
`Project`, `Codebook` and `Views` queries. `just ci` passes locally; the CI run waits for
a push. Exit check:

- **10 000 cases each**: every property test and the multi-replica simulation pass
  with `PROPTEST_CASES=10000`; `just test-deep` runs this in `just ci` from now on. The
  simulation injects every fault the design names, and a test checks that each one
  (including conflicted copies) actually occurs.
- **Every row of FORMATS §5.8 has a test** (`crates/core/tests/worked_cases.rs`), as do
  the writing rules of §6.
- **Performance budgets met** in a release WASM build: a command with its full rebuild
  takes 11.9 ms (budget 20 ms), `own_file_bytes` 2.7 ms (budget 30 ms), at 5 coders ×
  5 000 units. The core stays on the main thread. Recorded in
  `crates/core/ARCHITECTURE.md` §18.

**What the tests found** (both fixed, both now tested by name):

1. *A move could move another node.* After crossed moves leave a flagged group at top
   level, moving the other group of the cycle broke the cycle and the cancelled link
   came back, putting the flagged group inside it. Unmerging one side of a crossed merge
   likewise merged the other way. `MoveNode` and `UnmergeCode` now pin the flagged node
   where it is shown (`crates/core/ARCHITECTURE.md` §6, "only what you move moves").
2. *A move could land in the wrong position.* Siblings missing from a `children` list
   are ordered by the stamp of their `parent` register, which a move rewrites; a move
   now always writes the destination's order when it writes `parent`.

**Scope moved, as the roadmap already places it:** `AcceptCoder` and `AcceptUnanimous`
come with M6 (they need scopes), `ImportCodebook` with M8 (the codebook file).
`SetConsensus` is implemented now, so that the simulation covers consensus merging.

**Changes to documented interfaces:** `put_file` takes `now_ms` (for the clock-ahead
warning); `FileStatus` gained `Unreadable`; command and query JSON are tagged by
`"command"` / `"query"`; FORMATS §1.5 now spells out the canonical whitespace exactly
as the §4.1 example has it.

**Open problems**

1. The `Page` and `Agreement` budgets can only be measured once those queries exist
   (M4, M7). *(Measured; both within budget.)*
2. The rebuild has less than 2× headroom on the machine measured. Re-run `just bench` on
   the lab's slowest laptop during M3; if it misses, move the core into a worker.
3. The WASM bindings of `crates/core/ARCHITECTURE.md` §5.3 are still unwritten (M3). *(Done.)*
4. Conflict-free convergence assumes a sync client that keeps conflicted copies when one
   person writes from two devices at once; a network share that silently overwrites can
   lose that person's unsynced edits on a device that restarts before saving again
   (`crates/core/ARCHITECTURE.md` §17).

## M3 — Files and sessions in the browser

**Delivers**: `ProjectStore`, `DirectoryHandleStore`, `narrow`; recent projects; the
sync driver; identity picker and per-coder tab lock; save status and banners; fatal
handling; Home, NewProject, IdentityPicker and ProjectInfo screens; the manual
real-disk checklist in `TESTING.md`.

**Exit check** (end-to-end): create a project from a fixture; two coders on one folder
see each other's edits within 10 s; a duplicated own file is folded in; a truncated
teammate file raises a banner and recovers; a truncated own file and a newer-version
file block saving with bytes untouched; a second tab as the same coder is refused;
injected write failures raise and clear "Not saved". The manual checklist has been run
once on a local disk and its findings recorded.

**Implements**: `web/ARCHITECTURE.md` §4–§6 · `SPEC.md` §2.1, §3.

**Outcome** (2026-12-04)

Delivered: the WASM bindings and typed wrapper (with fatal handling), the storage layer
(`ProjectStore`, `DirectoryHandleStore`, `narrow`, recent projects), the sync driver,
identity with the per-coder Web Lock, save status, banners and the blocking dialog,
fatal handling, and the Home, NewProject, IdentityPicker, Workspace frame and
ProjectInfo screens. `just ci` passes locally; the CI run waits for a push.

Exit check, end to end in Chromium (`e2e/test_projects.py`): a project is created from a
fixture through the wizard; a second coder joining, and a teammate's file changing in the
folder, both appear for the other coder within 10 s; a duplicated own file is folded in
and listed as redundant, never deleted; a truncated teammate file raises a banner,
keeps its last content, and recovers; a truncated own file and a newer-version own file
block saving with their bytes untouched, and saving resumes when the file is restored;
a second tab as the same coder is refused; injected write failures raise "Not saved"
and it clears when writes succeed. Vitest covers the wrapper (including a real core
panic), storage and `narrow`, and the driver with fake timers.

**Open problems**

1. **The manual real-disk checklist has not been run** (`TESTING.md`, "Manual checks").
   It needs a person at a desktop with Chrome or Edge: the native folder picker cannot
   be driven by automation. M3 is complete once it has been run once on a local disk
   and its findings are recorded there.
2. The workspace shows a project overview until M4 brings units and coding. Because
   nothing in M3 edits through the UI, the end-to-end "edits" are a coder joining and
   coder files changed in the folder, as a teammate's app or a sync client would.
3. The default "All units" view of `SPEC.md` §2.1 step 6 is created with the view
   engine in M4.
4. Firefox and Safari show a notice instead of folder actions until M9 (done).

## M4 — Workspace

**Delivers**: view engine and `Page` / `Locate`; `focus`, `list`, `table`; the `text`
renderer with search highlighting; unit display; applying codes; code picker; bulk
apply; notes and discuss flags; the codebook panel (tree, add, rename, describe, color,
drag to move and reorder, delete, restore, merge, unmerge, duplicates, counts); view
editor; default view; keyboard map.

**Exit check**: the acceptance criteria of `SPEC.md` §4, §5 and §6 (except those about
code renderers).

**Implements**: `SPEC.md` §4–§6 · `crates/core/ARCHITECTURE.md` §10 ·
`web/ARCHITECTURE.md` §7–§9, §11.

**Outcome** (2026-12-04)

Delivered: in the core, the view engine (filters, natural order, grouping, seeded
shuffle) and the `Page` and `Locate` queries, plus three queries the plan did not name
but the workspace needed: `Select` (every unit of a view, for "Select all N"),
`Selection` (how many selected units carry each code, for the all/some/none marks) and
`Impact` (what a delete or merge touches, for its confirmation). `Codebook` also returns
the 12-color palette, so the UI does not keep a second copy. In the web app: the
workspace with resizable unit area and codebook panel; `focus`, `list` and `table`
layouts with group headings and paging; the `text` renderer with search highlighting;
unit display (my codes, others' codes, consensus, notes, discuss flags); the code
picker; bulk apply over a selection that may span pages; the codebook panel (tree with
colors, counts per coder on hover, duplicate/unknown/moved-back/no-group markers, add,
edit in a side sheet, move by menu or drag, delete and restore, merge and unmerge); the
view picker, search box and view editor with a live preview; the "All units" view on
project creation; the keyboard map; the last view and position restored per project
(stored as a view id and a position, never a unit id, since unit ids can be made from
the data: SECURITY.md §7). The coder list moved from the M3 overview card into Project
info.

Exit check, end to end in Chromium (`e2e/test_workspace.py`, 18 tests, on a 240-unit
fixture): a unit is coded, uncoded, annotated and flagged by keyboard alone; the keyboard
turns pages, moves and selects, and leaves keys typed into text fields alone; 200
selected units get a code in one command, so one stamp and one save; panel codes show
all/some/none of a selection; another coder's chips appear within one cycle of their
file being saved; the last view and position come back after reopening; search narrows,
counts and highlights. Every codebook action is driven by mouse and by keyboard
(dragging between rows and onto a group included); deleting a group with two coders'
codings and restoring it returns the same tree and leaves both coder files' codings
unchanged; a merged code counts as its target in counts, chips and a `has_code` view
until unmerged; two coders adding to one group both keep their codes; editing a node's
name while a teammate recolors it keeps both (the form sends only the fields changed in
it, and a teammate's edit arriving does not reset it). The three walks of
SPEC §6.3 are built in the editor; a saved view appears, is renamed and is deleted
(after confirmation) for another coder within 10 s; a filter naming a deleted code
matches nothing and is marked; a shuffled view shows the same order to two coders and
after reopening; a view naming an unknown renderer opens as text with a marker. The
concurrent cases of `FORMATS.md` §5.8 are covered by the core's
`crates/core/tests/worked_cases.rs`. `just bench`: `Page` takes 1.9 ms (grouped and
sorted), 0.5 ms (filtered and shuffled) and 0.3 ms (search) at 5 000 units × 5 coders,
within its 5 ms budget.

**Open problems**

1. Dialogs and the code picker move focus into themselves one frame after opening, so
   keys typed within that frame after `c` or `n` land elsewhere. The tests wait for the
   focus, as a person's next keystroke does; it has not been seen by hand.
2. The editor's marker for a filter naming an unknown coder shares its code with the
   deleted-code marker but has no end-to-end test of its own: the editor cannot produce
   such a filter, so it needs a crafted coder file.
3. "One save" for a bulk apply is checked as one command (one stamp on all 200 codings,
   all in the file), not by counting file writes.
4. Importing a codebook (SPEC §5.2, last row) is M8; the light/dark theme switch is not
   built yet. *(Both done, the switch in M10.)*
5. M3's open problems 2 and 3 are resolved (editing through the UI; the default view).
   The manual real-disk checklist (M3 open problem 1) is still waiting for a person.

## M5 — Code renderers

**Delivers**: line diff in the core; Shiki integration; `code` and `diff-prev`.

**Exit check**: the snapshot fixture shows the expected diffs; a text-only project never
requests a Shiki chunk (asserted from the network log in an end-to-end test).

**Implements**: `SPEC.md` §6.4 · `crates/core/ARCHITECTURE.md` §14 ·
`web/ARCHITECTURE.md` §8.

**Outcome** (2026-12-04)

Delivered: the line diff in the core (`similar`, Myers; 2 MB and 50 000-line limits per
side) and its `diffLines` export; Shiki 4.6 behind a dynamic import, with the JavaScript
regex engine, light and dark GitHub themes and 16 languages each loaded on first use; the
`code` renderer (line numbers, colors arriving after a plain first draw) and the
`diff-prev` renderer (unified diff with both line numbers, `+`/`−` marks, a summary, and
the first unit of a group shown whole); renderer options checked against their specs
before use. `SECURITY.md` gains T14 (data that makes the page slow) with the limits
that bound it.

Exit check: in Chromium (`e2e/test_renderers.py`), on the new snapshot fixture
(`e2e/fixtures/snapshots.csv`, rows out of time order, one snapshot with Windows line
endings), a view grouped by student and sorted by time shows exactly the expected added,
removed and kept lines for every snapshot, the first of each student whole, and treats
the Windows line endings as unchanged lines. A text-only project, worked in (coding,
search, choosing a code renderer in the editor without saving), requests no Shiki chunk,
and no script it loads contains Shiki; a Python view fetches only Shiki's core, two
themes and the Python grammar. Checked against mutations: importing Shiki statically
fails the text-only test. Also tested: `plain` draws without Shiki, colors arrive for
Python, and a value over the limits is shown whole with a note. The core's rules are
unit- and property-tested; the WASM path, including the limit error, is tested in
Vitest, as are the registry and option checks.

**Open problems**

1. **Which unit is "previous" is the previous one in the view as shown**: filters and
   an active search can skip units, so a snapshot may be compared with an earlier one
   than its true predecessor. This follows SPEC §6.4's "previous unit in the same group,
   in view order", but whether search (or filters) should narrow it is a product
   decision still to be confirmed.
2. Unchanged lines are not folded: a long file shows whole with its changes marked.
3. A crafted dataset can still make a page slow (accepted in SECURITY.md T14): a huge
   value is drawn whole, and Shiki's regex engine has no time limit.
4. The dark theme's token colors apply under the `dark` class, which nothing sets until
   the theme switch is built (M4 open problem 4). *(Built in M10.)*

## M6 — Compare and consensus

**Delivers**: `Compare` query; Compare screen; `SetConsensus`, `AcceptCoder`,
`AcceptUnanimous`; consensus in filters and unit display.

**Exit check**: `SPEC.md` §7 acceptance criteria.

**Implements**: `SPEC.md` §7 · `crates/core/ARCHITECTURE.md` §6–§7 (consensus commands,
`Compare`) · `web/ARCHITECTURE.md` §7.

**Outcome** (2026-12-10)

Delivered: scopes (all units, a view with its search, or a list of units), evaluated in
one place for the agreement and summary queries to reuse; the `Compare` query;
`AcceptCoder` and `AcceptUnanimous`; the Compare screen (a column per coder, rows marked
where coders differ, "Use Alex's", editing with the code picker, clearing, who set it and
when, "Accept unanimous" after saying how many units it sets and replaces); the
consensus as a column of the table layout, and its author in every layout. The consensus
filters existed since M4. `SetConsensus` now writes nothing when the consensus already
stands, as §6 of the core architecture says of every command; before, it wrote a new
stamp and took over the authorship.

Exit check, SPEC §7.3:

- **Coders' codings unchanged**: in Chromium (`e2e/test_compare.py`, 6 tests, two coders
  on one folder), the codings in both coder files are the same before and after setting,
  editing, replacing and clearing. In the core, a property test over random states
  checks that these commands write nothing but consensus entries.
- **"Accept unanimous" sets exactly its units**: compared with a brute-force rule in the
  property test (10 000 cases; a rule ignoring a third, differing coder fails it), and
  end to end against the coder file.
- **Consensus in views**: `has_code … consensus` and `no_consensus` are tested end to
  end. In summaries: since M7. **In exports: not yet**, because those are M8; this
  criterion is only fully met then.

**Open problems**

1. "Accept unanimous" replaces a different consensus someone chose on purpose, as SPEC
   §7.2 words it. The dialog says how many it replaces, but not which; there is no undo.
2. "Unresolved" lists every unit without a consensus, including units nobody has coded
   (as SPEC §7.1 defines it). Early in a project that is most of them; a view filtered
   by "coded" narrows it.
3. While the coder file that defines a code is missing, clearing a consensus that was the
   last use of that code changes how codes merged into it are displayed, until the file
   is back (FORMATS §5.4: such a placeholder exists only while used). No stored coding
   changes. Found by the property test; it follows from the merge rules, not from M6.
4. Compare does not show notes or discuss flags; they are in the workspace.

## M7 — Agreement and summaries

**Delivers**: the four statistics, overall rows and exclusion counts; Agreement screen;
summaries with group roll-ups and field breakdown; Summary screen.

**Exit check**: published reference values reproduced; the same inputs run through an
independent implementation (R `irr` or Python `krippendorff`) with outputs stored beside
the fixtures; `SPEC.md` §8 and §9 acceptance criteria.

**Implements**: `SPEC.md` §8–§9 · `crates/core/ARCHITECTURE.md` §9, §12.

**Outcome** (2026-12-10)

Delivered: the four statistics for any number of categories, per code, with overall
rows, exact-set agreement, exclusion counts and the reason whenever a figure is
undefined; the Agreement screen (scope, coders, the pairs behind a mean κ on demand);
summaries with group roll-ups and a breakdown by field; the Summary screen. Compare,
Agreement and Summary share one way of choosing units.

Exit check:

- **Published values**: Cohen 0.400, Fleiss 0.210 and 0.430, Krippendorff 0.095 and
  0.743 are reproduced. The design attributed the 0.210 example to Fleiss (1971); it is
  Wikipedia's, which names no source. The data of the 1971 paper (0.430) was added.
- **Independent implementation**: R's `irr` 0.84.1, pinned through `flake.nix`, agrees to
  12 decimals on every case, including a made-up project with missing codings
  (`just agreement-reference`). At first α differed for complete data with more than two
  raters. That is a bug in `irr` (its source skips a division there); a second package,
  `irrCAC`, and an algebraic identity confirm our value. Details in
  `crates/core/tests/fixtures/agreement/README.md`.
- **SPEC §8.4 and §9**: in Chromium (`e2e/test_agreement.py`), every figure on screen
  equals `irr`'s, header and rows change together with scope and coders, merged codes
  count as their target, and summary counts equal a count of the fixture. In the core,
  deleted codes disappear from the results and group totals stay within the coded units.
- **The CSV exports of both screens are not built**: this roadmap places them in M8, so
  "the CSV contains exactly the numbers shown" is checked there.

`Agreement` takes 16 ms on 5 000 units and 5 coders (budget 100 ms).

**Open problems**

1. A code nobody used in scope has 100% percent agreement (everyone judged it absent), as
   the core architecture §9.2 defines it. It raises the mean of that column, which says
   how many codes it covers. Leaving unused codes out of the mean is a product decision
   still to be confirmed.
2. A breakdown by field shows counts only; percentages are given for the total, as SPEC
   §9 asks. How many units of each value are coded is not shown.
3. The `Codebook` query takes 21 ms at the design size and reruns after every change. It
   has no budget and the refactoring here did not slow it, but it costs more than a
   rebuild of the state and is worth a look in M10. *(4 ms since M10.)*

## M8 — Exports, codebook import, bundles

**Delivers**: `codes.csv`, `annotations.xlsx`, codebook file export and import,
agreement and summary CSV, project bundle pack and unpack; Export dialog.

**Exit check**: every export equals its golden file; codebook round trip; bundle unpack
rejects path traversal, unexpected entries and oversize entries; `SPEC.md` §10
acceptance criteria.

**Implements**: `FORMATS.md` §7–§9 · `crates/core/ARCHITECTURE.md` §13.

**Outcome** (2026-12-10)

Delivered: everything listed. The four project exports are in an Export dialog; the
agreement and summary CSVs are downloaded from their screens; "Import codebook…" is in the
codebook panel's menu.

Exit check:

- **Golden files**: one fixture project is exported by the core's tests and, through the
  app in Chromium, by `e2e/test_export.py`; both compare with the same files. The workbook
  is compared cell by cell as read back, and its sheets contain no formula.
- **Codebook round trip**: importing the exported file into an empty project and exporting
  again gives the same bytes, for the fixture and for random codebooks.
- **Hostile bundles**: path traversal, absolute and renamed paths, unexpected files,
  folder entries, links, repeated names, oversize files, sizes that lie, too many coder
  files, invalid or foreign coder files, truncation and single changed bytes are all
  refused or harmless.
- **SPEC §8 and §9**: the agreement and summary CSVs hold the figures on screen, in full
  precision.

Decided while building, beyond what the design said:

- New limits (`FORMATS.md` §1.6): codebook files 5 MB and 50 groups deep; a bundle's files
  500 MB together.
- A command that would take the coder's own file over a limit is refused. Before, a file
  that the app could no longer read back could have been written.
- `summary.csv` also has `units_in_scope` and `units_coded`, because the percentages on
  screen cannot be derived without the latter. Columns of field values are named
  `<field>=<value>`, so a value can never look like another column.

**Open problems**

1. ~~Bundles open in the app only in Firefox/Safari mode.~~ Every browser opens them since
   (see "After 1.0.0").
2. Notes and discussion flags are in no export but the bundle, as designed (SPEC §10).
3. Importing a codebook cannot be undone in one step: each new top-level node has to be
   deleted.
4. CSV files can still be read as formulas by spreadsheet programs (SECURITY T11,
   accepted). Agreement and summary exist only as CSV.

## M9 — Firefox/Safari mode

**Delivers**: capability detection; private working copy; open from folder input and
from bundle (join on import); download coder file and bundle; undownloaded-changes
indicator; Safari notice; "Remove from this browser".

**Exit check**: `SPEC.md` §11 acceptance criteria on Playwright's Firefox and WebKit.

**Implements**: `SPEC.md` §11 · `web/ARCHITECTURE.md` §10.

**Outcome** (2026-12-10)

Delivered: everything listed.

Exit check, **met in Firefox, and in WebKit except for storage**: `e2e/test_browser_mode.py`
opens a project from a folder and from a bundle, codes it, puts the downloaded coder file
into a folder-mode project and finds the codings there, and imports an older folder without
loss. Playwright's Linux WebKit has no private file system (spike S2), so there the suite
runs on an in-memory stand-in. **Nothing has been run in Safari itself.**

Decided while building, beyond what the design said:

- No `joinCoderFiles`. Joining needs the project and its units to validate the files, which
  a session has; so `session.projectFiles()` returns the joined files instead.
- Importing or removing is refused while the project is open in another tab.
- A damaged coder file in the folder is skipped and named, as in folder mode, where a
  damaged file does not stop the others either. A changed `project.json` or
  `data/units.json` refuses the whole import.
- What counts as downloaded is kept per coder, includes a bundle, and includes a file that
  an import found to be identical outside. So a project just opened has no "changes".
- The close-tab question is asked on the home screen as well.

**Open problems**

1. **Safari coverage (needs a decision).** Either someone runs the Safari checklist in
   `TESTING.md` before each release, or the suite also runs on a macOS machine with
   Playwright's own browser download, outside the Nix toolchain; whether that build has a
   private file system is unverified. `e2e/test_platform.py` fails if the Linux build gains
   one.
2. A teammate's newer work arrives only when the folder is opened again; there is nothing to
   notice it by, since the browser gives no lasting access to the folder.

## M10 — Hardening and release

**Delivers**: final Content-Security-Policy; `cargo audit` and `npm audit` in CI;
accessibility pass (everything keyboard-reachable, labels, contrast); `SECURITY.md`
checked line by line against the implementation; a user guide; final `TESTING.md` and
`README.md`; version 1.0.

**Exit check**: every acceptance criterion in `SPEC.md` passes; the checklist in
`SECURITY.md` §6 is complete; no known limitation is undocumented.

**Outcome** (2026-12-10)

Delivered: everything listed, and the light/dark switch left over from M4.

Exit check:

- **Acceptance criteria**: `TESTING.md` lists the tests behind each one. Looking for them
  found three gaps, now closed: the "no units" message did not name the file; nothing tested
  directly that the app touches no file but the current coder's; nothing tested group totals
  on arbitrary projects. **Not shown to pass: SPEC §11 in Safari itself** (open problem 2).
- **`SECURITY.md` §6**: each item says how it is enforced. Trusted Types are now on, so the
  browser itself refuses HTML made from strings.
- **Audits**: the first run found three advisories in `serde_json` 1.0.154, published four
  days earlier, and a withdrawn `serde` release. Both were updated. The app was not exposed:
  the affected feature is off, and the published payload was refused by the old version too
  (`robustness.rs`, `deeply_nested_json_is_refused`).
- **Accessibility**: axe-core found contrast below WCAG AA, a missing heading, and wrong
  roles; the "Saving is blocked" dialog never took the keyboard focus. All fixed, and checked
  on every screen in both themes from now on.

**Open problems**

For a person to do:

1. The real-disk checklist (M3 open problem 1) has never been run.
2. The Safari checklist (M9 open problem 1) has never been run. Who runs it before a release,
   or whether a macOS machine does part of it, is undecided.
3. Nobody has used the app with a screen reader or at 200% zoom.
4. The GitHub workflows (CI, audit, deployment) have not run: nothing has been pushed.

Product decisions to confirm; the app does what is described until then:

5. "Accept unanimous" replaces a different consensus chosen on purpose (M6 open problem 1).
6. Filters and the search decide which unit is "previous" in `diff-prev` (M5 open problem 1).
7. Codes nobody used count as 100% in the mean percent agreement (M7 open problem 1).

---

## After 1.0.0

- **Codebook**: filled rows for what is on the unit, descriptions on pointing, everyone's codes
  side by side with the consensus (SPEC §5.4, §5.6).
- **One setup instead of named views** (SPEC §6): the project says what its columns are for,
  including one that holds codes; coders filter in a menu (§4.9). What the milestones above say about views is what was built then.
- **Navigation bar** below the units (SPEC §4.8): going on by each grouping column, lists with
  progress, staying within a group, next uncoded. In Firefox and Safari the downloads moved from
  a banner into Export, and opening a folder takes over a changed `project.json` (§11).
- **Project files first** (SPEC §3.1, §11): every browser opens a project's `.zip` and keeps the
  project itself; working in a folder is the second choice, in Chrome and Edge. The home screen
  shows each project's progress and coders. Everything is a quarter larger.
- **Side by side** (SPEC §5.6) is one thin column of circles per coder. How many agree is in
  Agreement, and the consensus is made in Compare only. Codes in the data are a coder like the
  others (§6.5).
- **Themes** (SPEC §4.10): all colors come from four theme colors and an accent, chosen in Settings.
- **Merge two projects** (SPEC §3.7): two copies coded apart become one file, or the app lists what
  would change. Two projects made separately from the same data are refused.

Open problem 8: a value of more than 50 000 lines, shown with "Changes since previous" in the
**table** layout, freezes the page for most of a minute (45 s measured; 1 s in a list). The
note above the code is what makes the browser slow there.

---

## Later

Consciously not in version 1. Each has a note on what the current design already does
to keep it possible.

| Item | Enabled by |
|---|---|
| Desktop app (Tauri) | `ProjectStore` is the only platform-specific interface; the web build is reused as is |
| Span coding | Reserved `spans` member and the three guarantees in `FORMATS.md` §10 |
| Undo / redo | Commands are explicit values; an inverse can be computed from the state before a command |
| Per-code keyboard shortcuts | A personal preference; needs no format change |
| Agreement at group level; pooled κ; set-based α | Statistics are generic over categories; roll-up already exists for summaries |
| Project encryption (a key pasted per project) | Would wrap the existing documents in a new `format`; the store interface is byte-oriented |
| Re-import / data updates | Unit ids are stable and chosen from id columns |
| Folder-of-files importer; other encodings; other layouts | The importer interface |
| Offline installation (PWA) | The app is already static and makes no network requests at run time |
| Validation against a specific sync client; instant change detection | The driver only needs list/read/write; polling can be supplemented by `FileSystemObserver` |
| Command-line tool (agreement, export from a folder) | The core is a plain Rust library with no browser dependency |
| Consolidating the codebook so old coder files can be archived | A command that re-writes every winning shared register into the current coder's file |
