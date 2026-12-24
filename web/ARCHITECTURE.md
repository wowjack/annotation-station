# Web app — architecture

> **Status:** everything here is implemented (version 2.0.0).
> Read the system overview in [`/ARCHITECTURE.md`](../ARCHITECTURE.md) first. User-visible
> behavior is in [`/docs/SPEC.md`](../docs/SPEC.md); file formats in
> [`/docs/FORMATS.md`](../docs/FORMATS.md); the core's API in
> [`/crates/core/ARCHITECTURE.md`](../crates/core/ARCHITECTURE.md).

## 1. Purpose and boundary

`web/` is the user interface and the only part of the system that touches the outside
world. It:

- draws everything the user sees and turns their actions into core commands;
- reads and writes files in the project folder (or in browser-private storage);
- supplies the core with the two things it must not obtain itself: the time and entropy.

It contains **no domain logic**. It never parses a project file, never decides how two
edits combine, never computes a statistic. If a question is "what does the data mean?",
the answer comes from a core query.

## 2. Stack and constraints

| | |
|---|---|
| Framework | Svelte 5 (runes), plain single-page app; no SvelteKit, no router library |
| Language | TypeScript, `strict` |
| Build | Vite; output is static files in `web/dist` |
| UI kit | shadcn-svelte (components copied into `src/lib/components/ui`), built on Bits UI and Tailwind CSS v4 |
| Syntax highlighting | Shiki, fine-grained bundle with the JavaScript regex engine, loaded on demand |
| Core | the WASM build of `crates/wasm`, imported as an ES module |
| Unit tests | Vitest |
| End-to-end tests | Python `pytest-playwright` (in `/e2e`) |

Constraints:

1. No network requests at run time other than loading the app's own files.
2. Study data is only ever written to the folder the user picked, or to
   browser-private storage, for projects kept in the browser (§10). Nothing else is persisted
   except small preferences (§6.3).
3. Data is rendered as text. `{@html}` is never used with anything derived from project
   files, source files or user input.
4. Platform-specific code lives only in `src/lib/storage`.

## 3. Structure

```
web/
├─ index.html                      contains the Content-Security-Policy <meta>
├─ package.json  package-lock.json  vite.config.ts  tsconfig.json  components.json
└─ src/
   ├─ main.ts  App.svelte  app.css
   ├─ lib/
   │  ├─ core/
   │  │  ├─ pkg/                   wasm-bindgen output (generated, git-ignored)
   │  │  ├─ types/                 TypeScript types generated from Rust (committed)
   │  │  └─ index.ts               typed wrapper: init, Session, import job, errors
   │  ├─ storage/
   │  │  ├─ store.ts               ProjectStore, SessionStore, Entry, narrow
   │  │  ├─ directory-handle-store.ts
   │  │  ├─ capabilities.ts        can this browser open folders in place?
   │  │  ├─ recent.ts              recent projects (IndexedDB)
   │  │  ├─ working-copies.ts      projects kept in the browser (OPFS, §10)
   │  │  ├─ backups.ts             files kept from before a conversion (OPFS, §10.1)
   │  │  └─ file-system-access.d.ts the Chromium-only API parts TypeScript lacks
   │  ├─ session/
   │  │  ├─ driver.ts              the sync cycle
   │  │  ├─ app-session.svelte.ts  reactive state: revision, status, warnings, queries
   │  │  ├─ project.ts             open a project folder; check and fill a new one
   │  │  ├─ working-copy.ts        import into, download and remove a working copy (§10)
   │  │  ├─ conversion.ts          projects from an earlier major version (§10.1)
   │  │  ├─ begin.ts               choose an identity under the tab lock, start syncing
   │  │  ├─ identity.ts            remembered identity per project, Web Lock
   │  │  └─ entropy.ts             now() and random bytes
   │  ├─ renderers/
   │  │  ├─ registry.ts            RendererDef, list of renderers, option checks ← plugin point
   │  │  ├─ Text.svelte  Code.svelte  DiffPrev.svelte  CodeLine.svelte
   │  │  ├─ languages.ts           the languages offered and the highlighting limits
   │  │  ├─ highlight.svelte.ts    colors that arrive after a value is drawn plain
   │  │  └─ shiki.ts               lazy highlighter (only ever imported dynamically)
   │  ├─ workspace/
   │  │  ├─ state.svelte.ts        WorkspaceState: the project and its codebook, the
   │  │  │                         selection, the target of a code click (§6.2)
   │  │  ├─ walk.svelte.ts         Walk: the units shown and the place among them (§6.2)
   │  │  ├─ remembered.ts          the place, kept in this browser (§6.3)
   │  │  ├─ moving.svelte.ts       Moving: codebook nodes up, down and by dragging
   │  │  ├─ described.svelte.ts    Described: which node's description is shown, and when
   │  │  ├─ dialogs.ts             what the codebook's two dialogs can be open for
   │  │  ├─ colors.ts              readable text color on a code's color
   │  │  └─ components/            Units (the three layouts), Field(s), Coding (Flag and
   │  │                            Comments: threads, CommentBox to write), CodeChip,
   │  │                            Chips, CodePicker, CodebookPanel (CodebookRow with
   │  │                            NodeMenus, CodebookNotices, Trash, Description),
   │  │                            NodeDialog, ConfirmDialog, SetupForm, SetupEditor,
   │  │                            ScopePicker, CodebookPicker, MergeCodebooks,
   │  │                            NavigationBar (Stepper, FilterMenu), ExportDialog
   │  ├─ new-project/              the wizard's parts: Destination and Source (state),
   │  │                            DestinationStep, PreviewTable
   │  ├─ download.ts               hand a file to the browser to save
   │  ├─ errors.ts                 what an exception says, and which kind it is
   │  ├─ bytes.ts                  comparing file contents
   │  ├─ text.ts                   counts in words
   │  └─ components/
   │     ├─ ui/                    shadcn-svelte components
   │     └─ …                      OptionsForm, Banners, Settings, ConversionNotice,
   │                               save-status.ts
   └─ screens/
      Home  MergeProjects  NewProject  IdentityPicker  Workspace  Compare  Agreement  Summary
      Codebooks  ProjectInfo  Fatal
```

`lib/core/index.ts` is the only module that imports from `pkg/`. It serializes requests,
parses responses into the generated types, converts thrown core errors into a typed
`CoreError`, and treats any other exception from the WASM module as fatal (§5.6): every
call goes through `call()`, which after a trap refuses all further calls and notifies
`onFatal` listeners once. (Tests import the test-only `panicForTest` from `pkg/`
directly; it exists only in debug builds.)

## 4. Storage

### 4.1 Interfaces

```ts
export interface Entry { name: string; size: number; modified: number }

/** A project folder: a real one, or a private one inside the browser. */
export interface ProjectStore {
  readonly kind: 'folder' | 'opfs';                       // later: 'tauri'
  list(dir: '' | 'data' | 'coders'): Promise<Entry[]>;    // files only, non-recursive
  read(path: string): Promise<Uint8Array>;
  write(path: string, bytes: Uint8Array): Promise<void>;  // whole-file replace
}

/** What the sync driver receives: read coder files, write exactly one. */
export interface SessionStore {
  listCoderFiles(): Promise<Entry[]>;
  readCoderFile(name: string): Promise<Uint8Array>;
  writeOwn(bytes: Uint8Array): Promise<void>;             // bound to coders/<me>.json
}

export function narrow(store: ProjectStore, coderId: string): SessionStore;
```

`ProjectStore.write` is used in exactly three places: project creation, Firefox/Safari
import into the private working copy, and (through `narrow`) the current coder's own
file. The driver is handed a `SessionStore`, so the code that runs continuously in the
background is *incapable* of writing any other file. There is no delete operation.

### 4.2 `DirectoryHandleStore`

One implementation over a `FileSystemDirectoryHandle` serves both kinds of store,
because a picked folder and the origin-private file system expose the same API:

| Operation | Implementation |
|---|---|
| `list` | iterate the directory handle; for each file entry, `getFile()` gives `size` and `lastModified` |
| `read` | `getFileHandle(name)` → `getFile()` → `arrayBuffer()` |
| `write` | `getFileHandle(name, {create: true})` → `createWritable()` → `write(bytes)` → `close()` |

`createWritable()` writes to a temporary swap file and replaces the target only when
`close()` succeeds, so a reader sees the old or the new content, never a partial file.
Chromium documents the final move as atomic "on most file systems".

To verify on real disks in milestone M3 (a manual checklist in `TESTING.md`): the swap
file's name and whether one is left behind after a crash; whether a leftover blocks the
next write; the exact exception names for a locked file, a full disk and a revoked
permission.

A future desktop shell adds a second implementation of `ProjectStore` over Tauri's
scoped file-system plugin. Nothing else in the app changes.

### 4.3 Capabilities and recent projects

`capabilities.ts` answers two questions. Can the browser keep working copies? Then projects can
be kept **in the browser** (§10), which is the main way. Is `showDirectoryPicker` available? Then
**folder mode** is offered too. Which one an open project is in is its store's `kind`.

In folder mode, `recent.ts` keeps `{ project id, name, directory handle, last opened }`
in IndexedDB (handles can be stored there). Reopening calls `queryPermission`, and on
`prompt` asks again with `requestPermission` from the user's click. No study data is
stored in IndexedDB.

## 5. Session driver

`driver.ts` connects a `SessionStore` to a core `Session`. All decisions about *what* to
write are the core's (`save_plan`); the driver only does I/O and timing.

### 5.1 The cycle

```
cycle():                                   // never overlaps with itself
  entries = store.listCoderFiles()         // *.json, not starting with "." or "~"
  for e in entries:
    if (size, modified) changed
       or (the file is one of mine and the save plan says write)
       or it was last read more than 60 s ago:
          try    session.putFile(e.name, await store.readCoderFile(e.name), now())
          catch  session.fileUnreadable(e.name, error.name)
  for each known file missing from two consecutive listings:
          session.fileGone(name)
  plan = session.savePlan()
  if plan.write:
          bytes = session.ownFileBytes()
          try    await store.writeOwn(bytes)
                 session.putFile(ownFileName, bytes, now())  // plan is now quiet
          catch  note the failure; stay dirty
  publish revision, status and warnings to the UI
```

- Re-reading my own file before writing is what folds in a second device's changes or a
  redundant copy, and what prevents overwriting a file I can no longer read.
- The 60-second re-read covers file systems whose modification times are too coarse to
  notice a quick rewrite.
- The two-listing rule tolerates tools that replace a file by delete-then-create.
- "One of mine" is `coders/<me>.json`; copies under other names are read whenever they
  change, like any file, and the core joins them into my document.
- If listing `coders/` fails, the cycle reads and writes nothing; a permission error
  marks the folder as needing **Reconnect**.
- A file that fails to read is reported (`fileUnreadable`) and read again next cycle.

### 5.2 When it runs

| Trigger | Delay |
|---|---|
| Timer, while the tab is visible | every 5 s |
| Tab becomes visible or gains focus | immediately |
| After a command | 2 s after the last command (at most 10 s after the first unsaved one) |
| Tab is being hidden or closed | immediately, best effort |

These four numbers are constants in one place.

### 5.3 Identity

- The identity picker is shown **every time a project is opened**. The coder last used
  for this project in this browser is preselected (kept in `localStorage`), but never
  resumed silently: several coders may share one machine and browser profile.
- The current coder's name is always visible in the top bar, with a "switch" action.
- Switching runs cycles until the save plan is quiet (or the user confirms abandoning
  unsaved edits after a failed write), releases the lock (§5.4), drops the session and
  opens a new one.
- Identity is self-declared. Nothing authenticates it.

### 5.4 One tab per coder

On choosing an identity the app takes a Web Lock named
`annotation-station/<project id>/<coder id>` and holds it for the life of the session.
If the lock is already held, the app says the project is open as that coder in another
tab and returns to the picker. Two tabs as *different* coders are fine; they see each
other through the folder like any two machines.

### 5.5 Status and failures

The top bar shows one of: **Saved**, **Saving…**, **Unsaved changes**, **Not saved**
(error), **Saving blocked**. Problems that need attention are persistent banners, not
transient toasts.

| Situation | Behavior |
|---|---|
| Write throws (file locked, disk full, …) | Stay dirty, retry on the next cycle. After 3 failures or 15 s: red "Not saved" banner with the error name. |
| Folder permission lost | "Not saved" banner with a **Reconnect** button (`requestPermission`). |
| Another coder's file is unreadable or invalid | Their last valid state stays in use; banner names the file; retried every cycle. |
| **My** file is unreadable, invalid, or from a newer app version | **No write.** Blocking banner: the file must be restored (for example from the drive's version history) or the app reloaded. Coding continues in memory only after the user acknowledges. |
| A redundant copy of a coder file exists | Listed in Project info as safe to delete by hand. The app never deletes it. |
| A coder's clock is far ahead | Warning naming the coder. |
| Tab closed with unsaved changes | `beforeunload` prompt. At most the last ~2 s of edits can be lost. |
| Core returns an error for a command | Shown next to the control that caused it; nothing changed. |

`driver.ts` computes the status (`saved`, `saving`, `unsaved`, `not_saved`, `blocked`;
`save-status.ts` has the words). **Switch coder** and **Close project** run a cycle, ask
before dropping changes that could not be saved, then close the session, which
releases the tab lock.

### 5.6 Core panics

Any exception from the WASM module that is not a `CoreError` means the core has trapped
and its memory can no longer be trusted. The wrapper then:

1. marks the session **dead** and stops the driver, so **nothing is written**;
2. shows a full-screen message: work up to the last "Saved" is safe in the coder file;
   reload to continue;
3. logs the panic message to the console.

## 6. Reactive state

### 6.1 Revision-driven queries

```ts
class AppSession {
  revision = $state(0);
  status   = $state<Status>('saved');
  warnings = $state<Warning[]>([]);

  query<T>(q: Query): T {          // called inside $derived
    this.revision;                 // subscribe
    return core.query(this.session, q);
  }
  async execute(c: Command) { … }  // calls core, bumps revision, schedules a cycle
}
```

`AppSession.view(codebook)` sees the state through another codebook (`setViewing`, core §5.2)
and bumps the revision; `viewing` is `null` for the one I code with.

Components declare what they show as `$derived(app.query({ … }))`. When anything changes
(a command, a teammate's file arriving), `revision` increases and the visible queries
re-run. Queries are page-sized, so re-running all visible ones is cheap; there is no
client-side cache or store of project data.

### 6.2 What the UI owns

Purely presentational state: current screen, page, search text, filters, the
groups one stays in and their order, layout, selection, open dialogs, panel sizes, theme. None of it is saved to the project.

The workspace keeps its part in one `WorkspaceState` per open session
(`lib/workspace/state.svelte.ts`), made once when its screen is (`App.svelte` makes the screen
anew for another session). Its project data (setup, codebook) are `$derived` queries as in §6.1;
its own state is the selection (a `SvelteSet`, which may span pages) and which dialog is open.
Its `walk` (`walk.svelte.ts`) is what is shown and where the coder is: the current page, also a
query, and as state the filters, page, active unit, search text, and the coder's layout and order
of the groups if they chose any.
`target()` answers which units a code click applies to (SPEC §4.3), and `toggleCode`
turns one click into one `set_codes` command over all of them, so a bulk apply is saved
together.

The filters start as the setup's (SPEC §6.1), and the remembered place, one among all units, is
looked up among the units they leave. From these it makes the one `View` every query of the
units takes: the filters of the menu (SPEC §4.9, `FilterMenu.svelte`), a `field_is` filter per group one stays in (§4.8,
`Stepper.svelte`) and a `text` filter for the search, with the grouping, order and page
size of the setup. `everything` is the same without filters; the place remembered for the
next time is the one in there.

The navigation bar (`NavigationBar.svelte`) is drawn from the core's `place` query: a stepper
per level, the counts and the next uncoded unit. The lists ask `beside` when they open. `go`
makes a unit active if it is on the page, and otherwise shows its page; leaving a group one
stays in stays within the next one.

Two rules keep coders from losing their place:

- `goToPosition` notes the units of the page it shows as `keep`, which the page query shows
  whether or not they still match. So coding a unit under "no codes" does not take it away.
  When units before them leave or join (a teammate's change), the page shown is the one the
  first kept unit is on now (`locate` with `keep`), not the same page number.
  `turn` looks up the next page's first unit *before* letting go of them, and goes to that
  unit, so none is skipped when the ones just coded leave.
- `stay` wraps every change to what is shown (filters, groups, layout, setup): it finds the
  current unit again afterwards, or starts from the first.

The filters in words, in the navigation bar and in the scope pickers, come from the core
(`PageInfo.filters`), as they do in exported files.
The keyboard map (SPEC §4.6) is one `keydown` listener on the window in
`Workspace.svelte`; it ignores keys while focus is in a text field or a dialog is open.

### 6.3 What is persisted in the browser

| Where | What |
|---|---|
| `localStorage` | last identity per project id; per project id, the major version a conversion notice was last accepted for (`annotation-station/converted/<project id>`, §10.1); for projects in the browser, the SHA-256 of each coder's last downloaded file (§10); last position, layout, order of the groups and whether the codebook is side by side per project id (`annotation-station/workspace/<project id>`; a position among all units and places in the setup's `group_by`, never a unit id, a field, a filter or a group one stays in, since those can be data); panel sizes (paneforge `autoSaveId`); light or dark, if chosen (`annotation-station/theme`), and the five colors (`annotation-station/colors`; anything but colors is ignored) |
| IndexedDB | recent-project directory handles (folder mode) |
| OPFS | the working copies of projects kept in the browser (§10), and the files of projects as they were before a conversion (`backups/`, §10.1) |

Everything in `localStorage` and IndexedDB is checked when read and falls back to the default when
it is not as expected, so no version of the app breaks on what another stored
(`docs/VERSIONING.md`).

## 7. Screens

| Screen | Purpose | Main core calls |
|---|---|---|
| Home | Open a `.zip` or a folder, start a new project, go on with one: the projects in the browser (`BrowserProjects`, which also downloads and removes them) and recent folders, each a `ProjectCard` with its progress (`describeProject` opens the project, asks, and frees it) | `Project`, `export` |
| NewProject | Wizard: destination → source files → importer → options → preview → what the columns are for (`SetupForm`) → names | `importers`, `ImportJob.*` |
| MergeProjects (dialog over Home) | Choose two `.zip` files, see who is in the merged project or why it was refused, download it. Keeps nothing | `combineProjects` |
| IdentityPicker | "Who are you?" | `Project`, `setIdentity` |
| Workspace | Walk through units and code them; edit the codebook | `Page`, `Values`, `Locate`, `Select`, `Selection`, `Impact`, `Codebook`, coding and codebook commands, `ImportCodebook` |
| SetupEditor (side sheet over ProjectInfo) | Change what the columns are for, with the wizard's `SetupForm` | `PutSetup` |
| Compare | See everyone's codes side by side; set the consensus | `Compare`, `SetConsensus`, `AcceptCoder`, `AcceptUnanimous` |
| Agreement | Run agreement statistics on a scope | `Agreement`, `AgreementPairs`, `export` |
| Summary | Code frequencies | `Summary`, `export` |
| Codebooks | List, make (empty or a copy), rename, lock, code with, compare and merge codebooks (`MergeCodebooks` shows the conflicts and collects the choices) | `Codebooks`, `CompareCodebooks`, `MergeCodebooks` (query and command), `CreateCodebook`, `RenameCodebook`, `LockCodebook`, `UseCodebook` |
| ExportDialog (dialog over the workspace) | Download codes, workbook, codebook, project bundle | `export` |
| ProjectInfo | What the columns are for, names in the data without a code, import recipe, coders, files, warnings | `Project`, `CreateNode` |

**Compare**, **Agreement**, **Summary**, **Codebooks** and **ProjectInfo** take the place of the unit area inside `Workspace.svelte`
(its `shown` state), under the same top bar, so the filters, page, search and selection are
still there on return.

**Which codebook is viewed** is decided in `Workspace.svelte` alone. Compare, Agreement and
Summary have a `CodebookPicker` (shown once there are several codebooks) that calls
`app.view`, and say how many codings it leaves out. Every other screen shows the codebook being
edited: mine, or the one **Edit** on the Codebooks screen chose, until "Back to your codebook" in
the panel or until Codebooks is opened again. `CodebookPanel` names the codebook, hides its
editing controls when it is locked, and for codings made with another codebook shows
(`CodebookNotices`) the current unit's `Outdated` answer with a button that moves it, and the count with a button that
adds the "Another codebook" filter. Compare's own choices (scope, what to show, page) last until it is
closed. Agreement and Summary send the same request to `query` and to `export`, so a
downloaded CSV answers the question on screen. Downloads go through `download.ts` (a blob
URL on a link with `download`), which the Content-Security-Policy allows. The workspace's
keyboard map is off while any of these screens is shown. The first three choose
their units with the same `ScopePicker`, which `WorkspaceState.scope()` turns into a
core scope. Agreement and Summary only format what their queries return; Agreement asks
for the pairs behind a mean κ when they are opened. Every row of Compare
comes from one `Compare` query and every button is one command. Editing a consensus
sends the whole new set (`SetConsensus`), read from a one-unit `Compare` query because
its row may already have left the list. When an action removes the row holding the
focused button, focus moves to the row that takes its place. The code picker is shared:
`CodePicker` is told what it is for, which codes are on, and what a toggle does.

Screen switching between the others is a `$state` value in `App.svelte`. Layout and interaction details are
in `SPEC.md` §4–§9.

## 8. Renderers (plugin point)

A renderer draws **one field of one unit**. The setup chooses a renderer per field.

### 8.1 Interface

```ts
export interface RendererProps<O = Record<string, OptionValue>> {
  value: string;                 // this field's value on this unit
  field: string;
  unit: UnitView;                // id and all fields of this unit
  prev: UnitView | null;         // previous unit in the same group, in the order shown
  next: UnitView | null;
  options: O;                    // the setup's options, already validated against `options`
  search: string | null;         // active search text
  codes: CodeLookup;             // the live codes of the codebook in use, by name
  core: { diffLines(oldText: string, newText: string): DiffLine[] };
}

export interface RendererDef<O = Record<string, OptionValue>> {
  id: string;                    // stored in the setup; never change once released
  label: string;
  description: string;
  options: OptionSpec[];         // same shape importers use → same generic form
  component: Component<RendererProps<O>>;
}

export const renderers: RendererDef[] = [text, featured, code, diffPrev];   // registry.ts
```

Rules for a renderer:

- a pure function of its props: no stores, no storage, no network;
- render values as text nodes; never `{@html}`;
- handle the empty string and `prev === null`;
- load heavy libraries with dynamic `import()` so projects that do not use the renderer
  never download them.

A setup that names a renderer id this build does not know (made by a newer build) is
drawn with `text` and a visible "unknown renderer" marker.

As built, `prev` and `next` are the core's `Neighbor` (id and fields): the adjacent
units of the same group **as shown**, so filters and an active search
decide which unit counts as previous. Options come from the setup, a shared file, so they
are untrusted: `resolveOptions` checks them against the renderer's specs before the
renderer sees them, replacing a missing, mistyped or unknown value by the default and
dropping unknown keys. Choosing another renderer in the setup form starts from that
renderer's defaults.

### 8.2 The renderers

| id | Options | Behavior |
|---|---|---|
| `text` | — | The value with whitespace preserved and long lines wrapped. A `[[name]]` naming a live code (`CodeLookup`, `WorkspaceState.codeLookup`) is drawn as its `CodeChip`, inline; other text is left as typed. Occurrences of the search text outside the chips are wrapped in `<mark>` (literal, case-insensitive match). `references.ts` makes the pieces and `Rich.svelte` draws them, also for coders' notes. |
| `featured` | — | `text` inside a box with the page's background, a border with a thick left edge in the primary color, and larger type. Fields drawn with any renderer but `text` take the whole width of the unit (`Fields.svelte`). Inside a table cell (`in-data-[slot=table-cell]`) it has the cell's text size. |
| `code` | `language` (choice) | Monospace with line numbers. Tokens from Shiki, drawn as `<span>`s whose color is set with `style:color`. `language: plain` skips Shiki. |
| `diff-prev` | `language` (choice) | Unified line diff between `prev`'s value of the same field and this value, from `core.diffLines`; added and removed lines are marked by background and by a `+`/`−` gutter (not by color alone); tokens colored as in `code`. For the first unit of a group, shows the value as `code` with a "first in group" note. |

### 8.3 Shiki

`shiki.ts` creates one highlighter with `createHighlighterCore` and
`createJavaScriptRegexEngine` (no WASM regex engine), two bundled themes (light and
dark), and a map from language id to a dynamic import, e.g.
`python: () => import('@shikijs/langs/python')`. Initial languages: Python, Java, C, C++,
C#, JavaScript, TypeScript, Go, Rust, R, SQL, HTML, CSS, JSON, Bash, Markdown. Adding a
language is one line. `codeToTokens` is used; `codeToHtml` is not.

As built (M5):

- Shiki 4.6, one package: languages and themes are imported as
  `shiki/langs/<id>.mjs` and `shiki/themes/<id>.mjs`. The themes are
  `github-light-high-contrast` and `github-dark-high-contrast` (the plain ones miss WCAG AA
  contrast on changed lines); each token carries both colors, drawn as `--light`/`--dark` custom
  properties and chosen by the `dark` variant.
- `languages.ts` (the list and the limits) is separate from `shiki.ts`, so a form can
  offer languages without loading Shiki. `shiki.ts` is only reached through
  `import("./shiki")` in `highlight.svelte.ts`; the build names every chunk holding Shiki
  `assets/shiki-*` (`vite.config.ts`) so an end-to-end test can check from the network
  log that a text-only project never downloads one, and that no script it does load
  contains Shiki. Showing Python fetches four chunks: Shiki's core, two themes and the
  Python grammar. The C++ grammar is the largest chunk (about 800 kB), hence the raised
  `chunkSizeWarningLimit`.
- A value is drawn plain at once and colored when its tokens arrive. Values longer than
  200 000 characters are not colored ("Too long to color."), and lines longer than 1 000
  characters are left uncolored (`tokenizeMaxLineLength`): Shiki colors about 200 kB of
  Python in 0.2 s, and its JavaScript regex engine has no time limit (SECURITY.md T14).
  If Shiki's lines ever failed to line up with the renderer's, the value stays plain
  with a note rather than coloring the wrong lines.
- `diff-prev` shows the whole text with changes marked (no folding of unchanged lines),
  a summary ("2 added, 1 removed since the previous unit"), both line numbers, and a
  `+`/`−` mark on changed lines. A text over the core's diff limits is shown whole with
  a note saying why.

### 8.4 Adding a renderer

1. Add `src/lib/renderers/<Name>.svelte` taking `RendererProps`.
2. Add a `RendererDef` to `registry.ts`.
3. Add an end-to-end test that shows a field with it on a fixture project.
4. Document it in `SPEC.md` §6.4.

## 9. Options form

`OptionsForm.svelte` renders any `OptionSpec[]` (choice, multi-choice, text, integer,
flag) and emits an `Options` value. It is used by the import wizard (specs come from the
core and are re-requested after every change) and by the setup form (specs come from
the chosen renderer).

## 10. Projects in the browser

Used for every project opened from a `.zip` or created in the browser, and for everything where
`showDirectoryPicker` is unavailable. The app does not write to the user's files there; it works on a **private working copy** in the origin-private file system and
the user moves files by hand.

- The working copy lives at OPFS `projects/<project id>/` with the normal layout and is
  driven by the same `DirectoryHandleStore` and the same driver. The only difference the
  driver sees is that nobody else writes there.
- **Open / refresh**: the user picks a `.zip` bundle or, without folder mode, the project folder
  with a directory file input (read-only). `importProject` (`session/working-copy.ts`)
  opens a core session on the chosen `project.json` and `data/units.json`, puts the coder
  files of **both sides** into it, and writes what `session.projectFiles()` returns: one
  **joined** file per coder. So importing can never lose anything already in the working
  copy. `project.json` is written last, so an interrupted first import is not openable and
  the next import completes it.
  - The folder's `project.json` replaces the copy's, since what it says about the columns can
    change; one in an older format version does not. `data/units.json` must be byte-identical
    to the copy's, because codings refer to its units; otherwise nothing changes.
  - A damaged coder file in the folder is left out and named on the identity screen. One
    from a newer app version stops the import, as does a file *in the copy* that cannot be
    read: it is never replaced.
- **One tab at a time**: a session holds the Web Lock `annotation-station/<project id>` in
  shared mode; importing and removing need it exclusively and are refused while any tab
  has the project open.
- **Publish**: "Project" in the Export dialog, and "Download" on the home screen
  (`downloadProject`), save the bundle. "My coder file" saves `<coder id>.json`, for the `coders/`
  folder of a team that has a project folder.
- **New project** is imported like any other and then offers its bundle.
- The Export dialog states that work is kept in this browser, and it and a dot on its button
  show whether there are changes since the last download
  (`session/downloads.ts`): `localStorage` keeps, per project and coder, a SHA-256 of their
  file as last downloaded, alone or in a bundle, or as last found unchanged by an import.
  Closing the tab with undownloaded changes prompts, on the home screen too.
- The app calls `navigator.storage.persist()`. **Safari may still delete a site's stored
  data after seven days without use**; the Export dialog says so in Safari and recommends
  downloading at the end of every session. The user agent decides who sees this, since
  nothing else reveals it; every browser on iOS counts as Safari.
- **Remove from this browser** deletes `projects/<project id>/`, `backups/<project id>/` (§10.1)
  and the project's `localStorage` entries, after warning about undownloaded changes.
  `storage/working-copies.ts` and `storage/backups.ts` call the OPFS API directly on the app's
  own private directories; `ProjectStore` still has no delete operation, so nothing that can reach a
  user's real folder is able to delete.
- A browser with neither folder access nor OPFS (older versions, some private windows) is
  told so on the home screen and offered nothing else.

Requirements: OPFS with `createWritable` (Safari 26+, Firefox 111+).

**Spike S2 (M0), checked under Playwright** (`e2e/test_platform.py` keeps these as
tests):

| | Chromium | Firefox | WebKit (Playwright's Linux build) |
|---|---|---|---|
| OPFS `createWritable`: readers see the old content until `close()`, the new content after it, and the old content after `abort()` | yes | yes | **no OPFS at all** |
| Directory file input (`webkitdirectory`) delivers every file with its relative path | yes | yes | yes |

Playwright's WebKit on Linux (engine version "Safari 26.4") exposes no Storage API and no
File System API: `navigator.storage` and `FileSystemDirectoryHandle` are undefined, on
the main thread and in workers, in ephemeral and persistent contexts. This is a property
of the test build, not of Safari, which ships OPFS. The worker fallback above does not
help, since there is no OPFS to reach. The end-to-end tests therefore run WebKit's
tests on an in-memory stand-in (`e2e/fake_opfs.js`): everything but storage is
WebKit's own. Real storage in Safari, and private windows (which Playwright does not have),
are the manual Safari checklist in `TESTING.md`.

### 10.1 Projects from an earlier major version

`session/conversion.ts`, `storage/backups.ts`, `components/ConversionNotice.svelte` (SPEC §3.8,
`docs/VERSIONING.md`).

- **Keep first.** Wherever files are read to work in them, the `compatibility` query (core
  ARCHITECTURE §4.1) is asked before anything is written. If a coder file is from an earlier
  major version, `prepareConversion` keeps the bytes as read in OPFS
  `backups/<project id>/<its version>/`, one folder per version the coder files were in, each laid
  out like a project folder: `project.json`, `data/units.json` and the coder files of that
  version (converted ones are left out). A coder
  file that differs from the one kept under its name is kept beside it as `<name> (2).json`, which
  the core joins when a folder with both is opened (`sideBySide`). The places are `openProject(store, true)` (folder mode,
  the projects list, switching coder) and `importProject`, which keeps both sides before writing
  the joined files into the working copy.
- **Tell once.** `IdentityPicker` shows `ConversionNotice` instead of the picker while
  `annotation-station/converted/<project id>` in `localStorage` is not the current major. It
  names the versions, lists each major release's notes and the losses, and offers the kept files as
  a `.zip` (`packFiles`: the bytes as they are, not converted). The download never refuses what was
  kept. With such second copies in it, it is no project bundle (FORMATS §9): unpacked, its folder
  can be opened. **Open and convert** records the
  major; **Cancel** goes home. In folder mode nothing has been written by then; a working copy
  was already joined by the import, with the originals kept. Opened again, it converts nothing,
  so while the user has not been told, `prepareConversion` makes the notice from the kept files
  (a session on them, as a project).
- Project info lists the kept versions (download, delete). Removing a project deletes
  `backups/<project id>/` with its working copy.
- If OPFS refuses (some private windows), the notice says the files are not kept and offers the
  download as the only copy.
- Working copies of older projects need nothing else: they are project files, converted like any.

## 11. Styling and UI kit

- Every size is in `rem`. The root font size (`app.css`) is 125% of the browser's, which makes
  text and controls that much larger and follows the user's own setting.
- Tailwind v4 through its Vite plugin; design tokens as CSS custom properties; light and
  dark following the system setting with a manual override.
- Dropdowns are the browser's own `<select>`, drawn by the `native-select` utility (`app.css`).
- shadcn-svelte components are added with its CLI and then belong to this repo. Expected
  set: button, input, textarea, checkbox, select, dialog, sheet, popover, tooltip,
  dropdown-menu, context-menu, command, tabs, badge, table, scroll-area,
  resizable, sonner. The CLI writes caret ranges into `package.json` (and rewrites
  existing exact versions); pin them exactly again after adding a component. Adding the
  whole set brings in `bits-ui`, `paneforge`, `svelte-sonner`, `mode-watcher` and
  `@internationalized/date` (M0 spike S5); all were checked against the
  Content-Security-Policy (SECURITY.md §6.1).
- Every color comes from five: four theme colors and an accent. `tokens()` in `lib/palette.ts`
  works out the value of each token in `app.css` from them. The four are sorted by luminance: in
  the dark the darkest is the page and the lightest the text, in the light the reverse; the two
  between are surfaces, borders and quiet text. The accent is for main buttons, focus, checked and
  pressed controls and progress. To add a theme, add four colors to `THEMES` in `lib/theme.ts`.
- `tokens()` moves a color toward black or white only as far as text needs to meet WCAG AA, on every
  surface it is used on. `palette.test.ts` checks this for each theme and accent and for thousands of
  random palettes. So components use tokens (`text-warning`, `bg-code`), not fixed colors that only
  suit one background. Code is shown on white or a near-black page, which Shiki's colors are made for.
- `lib/theme.ts` sets the tokens and the `dark` class on the root element before the app is mounted,
  and follows the system setting and other tabs. `Settings` (on the home screen and in the workspace's
  top bar) is where they are chosen. It does not use mode-watcher's `<ModeWatcher>` component, which
  emits an inline `<script>` that the Content-Security-Policy blocks.
- axe-core (a development dependency without dependencies of its own) checks every screen end to end.
- The codebook tree (nesting, drag to reorder and re-parent) is written for this app; no
  kit provides one. It is an ARIA `tree` of rows; each row's actions are in a dropdown
  menu (and a group's "+"), so everything dragging does is also reachable by keyboard
  ("Move up", "Move down", "Move to…"). Naming, describing and coloring happen in a side
  sheet.
- Small choosers (layout, filters, renderer per field) are native `<select>`
  elements: keyboard and screen-reader behavior for free, no `select` component needed
  so far.
- Biome lints Svelte templates but does not see uses inside `{#snippet}` blocks. Where a
  shadcn component uses an import only there, the import carries a
  `biome-ignore lint/correctness/noUnusedImports` comment saying so.
- In the codebook panel a code on the current unit fills its row (`solid` and `pale` in
  `colors.ts`). Who applied what (`WorkspaceState.appliedBy`) comes from the unit's `codes` in
  the `Page` result; `SideBySideHeader` and `SideBySideCells` add the columns to the same rows,
  so there is one tree, not one per coder. `Description` is a single element for the row
  pointed at, not a tooltip per row.
- A code's color is applied with `style:background-color` on its chip; the chip's text is
  black or white, whichever contrasts more (`textOn` in `palette.ts`). Color is never the only carrier of meaning: chips always show
  the code's name.
- Lists and tables are paginated by the core (`page_size`), so no virtual-scrolling
  library is needed.

## 12. Security-relevant rules

Summarized here because they constrain everyday UI work; the reasoning is in
[`/SECURITY.md`](../SECURITY.md).

- `index.html` carries the Content-Security-Policy; do not add inline scripts, external
  hosts, analytics, fonts or icons from a CDN.
- No `{@html}`, `innerHTML`, `eval` or `new Function` with data. Trusted Types make the
  browser refuse them (`lib/trusted-types.ts`); a new library may need this checked.
- Files chosen by the user are handed to the core as bytes; the UI does not parse them.
- Folder access is requested for the one folder the user picks, when they pick it.
- Downloads are created from bytes the core produced, with a fixed MIME type and a file
  name the core supplies.

## 13. Browser support

| Browser | Mode | Notes |
|---|---|---|
| Chrome, Edge (desktop, current) | In the browser, or folder mode | Primary target |
| Firefox 111+ | In the browser | |
| Safari 26+ | In the browser | Seven-day storage deletion risk (§10) |
| Mobile browsers | Not supported | |

## 14. Testing

### 14.1 Vitest (`web/tests`)

Run in Node against the real WASM core (loaded from `pkg/` with `initSync`).

- `DirectoryHandleStore` against an in-memory fake of the directory-handle API subset.
- The driver with a fake `SessionStore` and fake timers: change detection, the 60-second
  re-read, the two-listing rule, no write while blocked, retry after a failed write,
  flush on hide.
- `narrow`: writes go only to `coders/<me>.json`.
- The core wrapper: error conversion, fatal handling.
- Renderer registry: unique ids, valid option specs.
- The default Trusted Types policy: passes paneforge's cursor rules and nothing else.

### 14.2 End-to-end (`/e2e`, pytest-playwright)

The app is built and served with `vite preview`. **No native file dialog is ever
opened:** a Playwright init script replaces `window.showDirectoryPicker` with a function
returning a directory handle inside OPFS, which has the same API as a picked folder.
Tests seed and inspect that directory with `page.evaluate`. Two pages in one browser
context share it, which gives two real coders on one "folder".

Scenarios (Chromium):

- create a project from each fixture source file and importer;
- code units in each layout; bulk apply; comments and flags; search and highlighting;
- codebook: create, rename, recolor, move, reorder, delete, restore, merge, unmerge;
- codebooks: copy, edit a copy, switch to it and review what waits, lock and unlock, what
  changed, merge two copies with a conflict (`test_codebooks.py`);
- two coders: an edit by one appears for the other within a cycle;
- a duplicated own file is folded in; a truncated teammate file raises the banner and
  recovers; a truncated own file blocks saving and its bytes are left untouched; a
  newer-version file blocks saving;
- the same coder in a second tab is refused; switching identity;
- injected `createWritable` failures raise and clear the "Not saved" banner;
- compare and consensus; everybody starting one at a time with the disagreements, as a project
  can say (`test_starting_filters.py`); agreement numbers equal the fixtures;
  every export equals its golden file (via Playwright's download API).

Projects in the browser are tested in all three engines with bundles
(`test_project_file.py`), and without folder mode on Playwright's Firefox and WebKit builds with the picker
absent: open from a directory input and from a bundle, code, download the coder file,
re-import and check that nothing is lost. WebKit runs on a stand-in for OPFS (§10).

**Spike S3 (M0): the init-script approach works** in Chromium. The `fake_folder` fixture
in `e2e/conftest.py` installs it; a file written through `createWritable` by one page is
listed and read by another page of the same context, and `queryPermission` on the
returned handle answers `granted`. Each test gets a fresh context, hence an empty
folder. The build-flag fallback is not needed.

Every end-to-end test also fails automatically if any page of its context logs a
console error, throws, violates the Content-Security-Policy (recorded through
`securitypolicyviolation` events) or requests another origin (SECURITY.md §6.2). This
was confirmed to catch each kind of problem in all three browsers. Tests that provoke a
violation on purpose carry the `expects_violations` marker.

`test_accessibility.py` runs axe-core on every screen and dialog in both themes
(Chromium); `test_security.py` tries to get past the policy in all three browsers.

### 14.3 Manual checklist

Real disks and sync clients cannot be automated this way. `TESTING.md` carries a manual
checklist (written in M3): local disk behavior of `createWritable`, permission
persistence across restarts, removable drives; and, once the lab chooses a sync client,
that client's handling of swap files, replacements and conflicts.
