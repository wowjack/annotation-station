# Web app — architecture

> **Status:** everything here is implemented (version 1.0.0).
> Read the system overview in [`/ARCHITECTURE.md`](../ARCHITECTURE.md) first. User-visible
> behavior is in [`/docs/SPEC.md`](../docs/SPEC.md); file formats in
> [`/docs/FORMATS.md`](../docs/FORMATS.md); the core's API in
> [`/crates/core/ARCHITECTURE.md`](../crates/core/ARCHITECTURE.md).

## 1. Purpose and boundary

`web/` is the user interface and the only part of the system that touches the outside
world. It:

- draws everything the user sees and turns their actions into core commands;
- keeps projects in the browser's private storage, reads the files the user chooses and
  hands over files to download;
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
2. Study data is only ever written to browser-private storage (§4) and to files the user
   downloads. Nothing else is persisted except small preferences (§6.3).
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
   │  │  ├─ types.ts               TypeScript types generated from Rust (committed)
   │  │  └─ index.ts               typed wrapper: init, Session, import job, errors
   │  ├─ storage/
   │  │  ├─ places.ts              the directories of OPFS; writing whole files, deleting
   │  │  ├─ project-store.ts       ProjectStore: the files of one project (§4.1)
   │  │  ├─ working-copies.ts      the projects in this browser (§4.2)
   │  │  ├─ shelf.ts               Shelf: files kept beside a project (§4.3)
   │  │  ├─ local.ts               the little that is kept in `localStorage`
   │  │  └─ capabilities.ts        can this browser keep projects, and for how long?
   │  ├─ session/
   │  │  ├─ projects.ts            open, add, replace, describe, download and remove projects
   │  │  ├─ earlier.ts             the project as it was before it was replaced (§5.5)
   │  │  ├─ lock.ts                one tab per project (§5.1)
   │  │  ├─ app-session.svelte.ts  reactive state: revision, save status, queries, commands
   │  │  ├─ saver.ts               when my file is written (§5.2)
   │  │  ├─ downloads.ts           what exists outside this browser (§10)
   │  │  ├─ identity.ts            the coder last used per project, and the numbers of its copies
   │  │  └─ entropy.ts             now() and random bytes
   │  ├─ renderers/
   │  │  ├─ registry.ts            RendererDef, list of renderers, option checks ← plugin point
   │  │  ├─ Text.svelte  Featured.svelte  Code.svelte  DiffPrev.svelte
   │  │  ├─ Rich.svelte  CodeLine.svelte   a text, and a line of code, as they draw it
   │  │  ├─ references.ts          codes named in a text as `[[name]]`, and search matches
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
   │  │  ├─ start.ts               where a workspace starts that goes on from another one (§7)
   │  │  ├─ dialogs.ts             what the codebook's two dialogs can be open for
   │  │  ├─ comments.ts            the id of the box in which a comment is written
   │  │  ├─ colors.ts              readable text color on a code's color
   │  │  └─ components/            Units (the three layouts), Field(s), Coding (Flag and
   │  │                            Comments: threads, CommentHead, CommentBox to write),
   │  │                            CodeChip, Chips, CodePicker, CodebookPanel (CodebookRow
   │  │                            with NodeMenus and CommentCount, CodebookNotices with
   │  │                            Recheck and WhatChanged, Trash, Description, CodeComments),
   │  │                            LeaveOut (a button that asks), LeftOutList, LeftOutNote,
   │  │                            NodeDialog, ConfirmDialog, SetupForm, SetupEditor,
   │  │                            ScopePicker, CodebookPicker, MergeCodebooks, Refusal,
   │  │                            NavigationBar (Stepper, FilterMenu), ExportDialog
   │  ├─ merge/                    merging a project file (§7.1)
   │  │  ├─ state.svelte.ts        MergeState: choosing, finishing and undoing a merge
   │  │  ├─ review.svelte.ts       Review: what is new in the file, and what I decide
   │  │  ├─ stored.ts              MergeStore: the file and the decisions, kept for later (§5.6)
   │  │  ├─ words.ts               every change, conflict and choice in words
   │  │  └─ …                      Kinds, List (Row), Details (Settle, SettleNew, Change,
   │  │                            Way, Value, NodeChip), LastMerge, EarlierStates, GoBack
   │  ├─ import/                   making units from a file, for a new project or to add them
   │  │  ├─ source.svelte.ts       Source: the file, the importer, its options, what comes of them
   │  │  ├─ added.ts               what was added, to be told once the project is open again
   │  │  └─ …                      SourceSteps (file, importer, options), UnitsTable, Notes,
   │  │                            AddUnits with WhatIsNew (SPEC §2.7)
   │  ├─ theme.ts                  light or dark, and the colors in use (§11)
   │  ├─ palette.ts                every color of the app from five (§11)
   │  ├─ trusted-types.ts          the one policy of the app's own (SECURITY.md §6.1)
   │  ├─ setup-words.ts            what the columns are for, in words
   │  ├─ keys.ts                   whether a key is for the screen, and whether the focus is lost
   │  ├─ download.ts               hand a file to the browser to save
   │  ├─ errors.ts                 what an exception says, and whether something is not there
   │  ├─ text.ts                   counts and times in words
   │  ├─ utils.ts                  what the shadcn-svelte components import
   │  └─ components/
   │     ├─ ui/                    shadcn-svelte components
   │     └─ …                      Ask (a question in a dialog), Section (a part of a page),
   │                               Problem, OptionsForm, IntegerInput, Marked (a text with what
   │                               differs marked), Banners, ProjectCard, Settings
   └─ screens/
      Home (BrowserProjects)  NewProject  IdentityPicker  Workspace  Merge  Compare  Agreement
      Summary  Codebooks  ProjectInfo  Fatal
```

`lib/core/index.ts` is the only module that imports from `pkg/`. It serializes requests,
parses responses into the generated types, converts thrown core errors into a typed
`CoreError`, and treats any other exception from the WASM module as fatal (§5.4): every
call goes through `call()`, which after a trap refuses all further calls and notifies
`onFatal` listeners once. (Tests import the test-only `panicForTest` from `pkg/`
directly; it exists only in debug builds.)

## 4. Storage

Projects are kept in the origin-private file system (OPFS), which belongs to the site and to
this browser profile. The app never asks for access to the user's own files.

```
projects/<project id>/                 the files of one project (FORMATS)
pending/<project id>/project.zip       what is to take their place (§5.5)
earlier/<project id>/<time>.zip        what they were before that, and
earlier/<project id>/<time>.json       what followed (§5.5)
merges/<project id>/<coder id>/        the file somebody is merging (§5.6)
```

`places.ts` names these directories. Every write goes through its `writeWhole`, which uses
`createWritable()`: the browser writes to a copy and replaces the file only when `close()` succeeds,
so a reader sees the old or the new content, never a partial file. A new file is there, empty, from
before its first content is, and stays so if that cannot be written. So **an empty file counts as
none**, wherever files are read or listed.

### 4.1 One project: `ProjectStore`

```ts
class ProjectStore {
  read(path: string): Promise<Uint8Array>;
  write(path: string, bytes: Uint8Array): Promise<void>;  // whole-file replace
  files(): Promise<ProjectFile[]>;                        // all; none without project.json
  lastSaved(): Promise<number | null>;
}
```

It takes only `project.json` and files called after an id in `data/` and `coders/`
(`docs/FORMATS.md` §1.3), and refuses any other path. It cannot delete.

`ProjectStore.write` is used in three places: when a project is added (`addProject`), when all of
its files are replaced (`replaceFiles`, §5.5), and for the current coder's own file.

### 4.2 All projects: `working-copies.ts`

Lists, finds, makes and deletes the directories of projects, and replaces all files of one. Deleting
a project deletes what is kept beside it too, and the project itself last: until that is gone,
removing it can be tried again. It makes nothing on the way, since storage may be full.

### 4.3 Beside a project: `Shelf`

A `Shelf` is a directory of whole files that belong to a project but are no part of it: `pending`,
`earlier` or `merges`, and the path within. It reads, writes, lists and removes files by name, and
cannot be made for `projects`.

### 4.4 Capabilities

`capabilities.ts` answers two questions. Can the browser keep projects? If not, the home screen
says so and offers nothing else. Is it one that deletes a site's data after seven days without use?
Then the Export dialog says so (§10).

## 5. An open project

### 5.1 Opening, one tab at a time

`openProject` takes the Web Lock `annotation-station/<project id>` **before it reads anything** and
holds it until the project is closed. So what a session holds in memory and what is stored cannot
drift apart: nobody else writes there. If the lock is taken, the app says that the project is open
in another tab. Adding and removing a project take the same lock.

All files go to the core at once (`Session.open`), which refuses the project if any of them is
damaged. `OpenedProject.close()` frees the session and lets go of the lock; it resolves when another
tab can have the project, so that opening it again right after works.

The identity picker is shown **every time a project is opened**. The coder last used for this
project in this browser is preselected (kept in `localStorage`), but never resumed silently: several
coders may share one machine and browser profile. If there is none, nobody is preselected, since the
project most likely comes from the coder who is there. Switching the coder closes the project and
opens it again. Identity is self-declared; nothing authenticates it.

`localStorage` also keeps, for each coder, which of their copies of the project is the one here
(`docs/FORMATS.md` §1.4). It is given to the core with who they are. If it is not known (they work
in this browser for the first time), the core draws a new number.

### 5.2 Saving

`saver.ts` decides when something is written that changes while I work. A saver gets one function
that writes its file and nothing else, so what runs in the background is *incapable* of writing any
other. There are two: one for my coder file, and one for what I decide about a merge (§5.6), which
`AppSession.saves` makes, so that both are saved before the project closes and stop together.

| Trigger | Delay |
|---|---|
| After a command | 0.5 s after the last command (at most 2 s after the first unsaved one) |
| The tab is hidden or closed; the project is closed | immediately |
| A write failed | 5 s, or as after a command once something else changes |

The bytes are taken before the write waits for anything. A command that arrives meanwhile is for the
next write, with the delays counted from that command; writes never overlap. What changed during a
write that fails is tried before the project closes. A coder who joins is saved before the workspace
opens.

### 5.3 Status and failures

The top bar shows one of: **Saved**, **Saving…**, **Not saved**. Problems that need attention are
persistent banners, not transient toasts.

| Situation | Behavior |
|---|---|
| A write fails (storage full, …) | "Not saved" at once, with the browser's reason and a button that downloads the project, unsaved changes included. It stays until a write works. |
| A coder's clock is far ahead | Banner naming the coder. |
| Tab closed with changes not saved or not downloaded | `beforeunload` prompt. |
| Core returns an error for a command | Shown next to the control that caused it; nothing changed. A dialog stays open and says it itself (`Refusal`), as it covers the rest. |

**Switch coder** and **Close project** save first and ask before dropping changes that could not be
saved, whether of my work or of what I decided about a merge (`AppSession.unsaved`).

### 5.4 Core panics

Any exception from the WASM module that is not a `CoreError` means the core has trapped
and its memory can no longer be trusted. The wrapper then:

1. stops the saver, so **nothing more is written**;
2. shows a full-screen message: work up to the last "Saved" is safe in the coder file;
   reload to continue. It does so a moment later (`queueMicrotask`): most calls are made while
   Svelte works out what to show, when no state may change;
3. logs the panic message to the console.

Nothing may call into the core after that, not even to free something: `free` does nothing then.

### 5.5 Replacing all files

A merge, adding units, and going back to an earlier state put other files in the place of all files
of a project. That must happen completely or not at all, and OPFS replaces only one file at a time. So
`OpenedProject.replace`, under the lock that the project is open with:

1. writes the whole new state to `pending/<project id>/project.zip`. If that fails, nothing has
   changed and the session goes on;
2. opens the project again. **Opening always looks for a pending file first**, writes its files over
   the project's, deletes the ones that are not in it, and then the pending file. Only then does
   anybody work in the project.

If the browser is closed after step 1, or writing fails, the next opening does step 2 again from the
start. The app then says that the project is finished when it is opened again (`ReplacedLater`).
Until then, whatever reads a project without opening it (its card, what is not downloaded, the
download on the home screen) reads the pending file.

`AppSession.replace` wraps this for a session: it saves, refuses commands from then on, keeps the
present state with `keepEarlier` (`earlier.ts`: the last ten, each a `.zip` and a note of what
followed), and ends. Two methods do more before that:

- `addUnits` forgets that my work was downloaded (§10): the units are mine, but not in my file.
- `returnTo` takes the files of an earlier state, and forgets which copies are the ones here
  (`forgetCopies`): others can have what this copy did after that state, so whoever goes on does it
  in another copy of theirs (`docs/FORMATS.md` §1.4).

Both forget **before** the pending file is written, because from then on the new files are the
project, even if the browser is closed. If nothing was replaced, what was forgotten is remembered
again. After `ReplacedLater` it is not: the files will be replaced.

`MergeState.replace` runs all of them, so that none begins while a file is being read or compared
(§7.1). The screen says what is being done and takes no input until it failed or another screen is
there, and a file that is dropped meanwhile is ignored.

### 5.6 The file being merged

`MergeStore` (`merge/stored.ts`) keeps one file per project and coder, so that a merge can be
finished later and done again after it was undone:

```
merges/<project id>/<coder id>/theirs.zip    the file as it was chosen
merges/<project id>/<coder id>/merge.json    { file, decisions, done }
```

`decisions` is what the core gives out (`Incoming.decisions()`), and the core checks it when it gets
it back. `done` is `null` until the merge is finished, and then what there is to say about it: which
earlier state is the one before it, how many changes came in, and the units that codes came in on.
Another file takes the place of the one before. A merge that cannot be read is named, and can be
discarded; the project does not depend on it.

## 6. Reactive state

### 6.1 Revision-driven queries

```ts
class AppSession {
  revision     = $state(0);
  save         = $state<SaveState>({ status: 'saved', error: null });
  undownloaded = $state(false);

  query<T>(q: Query): T {          // called inside $derived
    this.revision;                 // subscribe
    return this.project.session.query(q);
  }
  execute(c: Command) { … }        // calls the core, bumps revision, tells the saver
}
```

`AppSession.view(codebook)` sees the state through another codebook (`setViewing`, core §5.2)
and bumps the revision; `viewing` is `null` for the one I code with.

Components declare what they show as `$derived(app.query({ … }))`. When a command changes anything,
`revision` increases and the visible queries re-run. Queries are page-sized, so re-running all
visible ones is cheap; there is no client-side cache or store of project data.

### 6.2 What the UI owns

Purely presentational state: current screen, page, search text, filters, the groups one stays in and
their order, layout, selection, open dialogs, panel sizes, theme. None of it is saved to the
project.

The workspace keeps its part in one `WorkspaceState` per open session
(`lib/workspace/state.svelte.ts`), made once when its screen is (`App.svelte` makes the screen
anew for another session). Its project data (setup, codebook) are `$derived` queries as in §6.1;
its own state is the selection (a `SvelteSet`, which may span pages) and which dialog is open.
Its `walk` (`walk.svelte.ts`) is what is shown and where the coder is: the current page, also a
query, and as state the filters, page, active unit, search text, and the coder's layout and order
of the groups if they chose any.
`target()` answers which units a code click applies to (SPEC §4.3), and `toggleCode`
turns one click into one `set_codes` command over all of them, so a bulk apply is saved
together. Comments being written are kept in `commentDrafts` while something else is shown.
`sayRight` says that my codes on some units are still right (SPEC §4.12); which units that was
about is kept until something else changes or one goes on to others (`saidRight`), to be able to take
it back. `toggleNothing` does the same for "Nothing applies" with `set_nothing_applies`. What
the units carry, for the panel and the picker, is one `Selection` query. `leaveOut` also takes
units that are gone out of the selection, and shows those now in their place.

The filters start as the setup's (SPEC §6.1), and the remembered place, one among all units, is
looked up among the units they leave. From these it makes the one `View` every query of the units
takes: the filters of the menu (SPEC §4.9, `FilterMenu.svelte`), a `field_is` filter per group one
stays in (§4.8, `Stepper.svelte`) and a `text` filter for the search, with the grouping, order and
page size of the setup. `everything` is the same without filters; the place remembered for the next
time is the one in there.

What is typed in the search box is `typed`, and becomes the search a moment after the last key
(`type`). Whatever else ends or changes the search ends that wait, too, as does leaving the
workspace (`stopTyping`), so that no text comes back that is not in the box any more.

The navigation bar (`NavigationBar.svelte`) is drawn from the core's `place` query: a stepper
per level, the counts and the next uncoded unit. The lists ask `beside` when they open. `go`
makes a unit active if it is on the page, and otherwise shows its page; leaving a group one
stays in stays within the next one.

Two rules keep coders from losing their place:

- `goToPosition` notes the units of the page it shows as `keep`, which the page query shows
  whether or not they still match. So coding a unit under "not coded" does not take it away.
  When units before them leave or join, the page shown is the one the first kept unit is on now
  (`locate` with `keep`), not the same page number.
  `turn` looks up the next page's first unit *before* letting go of them, and goes to that
  unit, so none is skipped when the ones just coded leave. If that unit leaves with them, it is the
  next one that stays. A position after the last unit is that of the last one.
- `stay` wraps every change to what is shown (filters, groups, layout, setup): it finds the
  current unit again afterwards, or starts from the first.

The filters in words, in the navigation bar and in the scope pickers, come from the core
(`PageInfo.filters`), as they do in exported files.
The keyboard map (SPEC §4.6) is one `keydown` listener on the window in
`Workspace.svelte`; it ignores keys while focus is in a text field, while a dialog is open, and
those that a menu or a field has used already (`defaultPrevented`). Keys that code do nothing while
the codebook shown is not mine.

### 6.3 What is persisted in the browser

| Where | What |
|---|---|
| `localStorage` | last identity per project id; the number of the copy here per project and coder (§5.1); the SHA-256 of each coder's last downloaded file (§10); last position, layout, order of the groups, whether the codebook is side by side and whether code is shown in full per project id (`annotation-station/workspace/<project id>`; a position among all units and places in the setup's `group_by`, never a unit id, a field, a filter or a group one stays in, since those can be data); panel sizes (paneforge `autoSaveId`); light or dark, if chosen (`annotation-station/theme`), and the five colors (`annotation-station/colors`; anything but colors is ignored) |
| OPFS | the projects, and what is kept beside them (§4) |

Everything in `localStorage` is checked when read and falls back to the default when
it is not as expected, so no version of the app breaks on what another stored
(`docs/VERSIONING.md`).

## 7. Screens

| Screen | Purpose | Main core calls |
|---|---|---|
| Home | Open a `.zip`, start a new project, go on with one: the projects in the browser (`BrowserProjects`, which also downloads and removes them), each a `ProjectCard` with its progress (`describeProject` opens the project, asks, and frees it) | `Project`, `export` |
| NewProject | Wizard: source file → importer → options → preview → what the columns are for (`SetupForm`) → names | `importers`, `ImportJob.*` |
| IdentityPicker | "Who are you?" | `Project`, `setIdentity` |
| Workspace | Walk through units and code them, and look again at those that need it; edit the codebook and discuss it; leave units out | `Page`, `Values`, `Locate`, `Select`, `Selection`, `Impact`, `Codebook`, `NodeComments`, `Recheck`, coding and codebook commands, `ImportCodebook`, `LeaveOut` |
| Merge | Take in a project file: go through what is new, decide, merge; undo that or go back to an earlier state (§7.1) | `Incoming.*`, `Compare` |
| SetupEditor (side sheet over ProjectInfo) | Change what the columns are for, with the wizard's `SetupForm` | `PutSetup` |
| Compare | See everyone's codes side by side, and their comments and flags (`CommentsDialog`); set the consensus; leave out a coding | `Compare`, `SetConsensus`, `AcceptCoder`, `AcceptUnanimous`, `LeaveOut` |
| Agreement | Run agreement statistics on a scope | `Agreement`, `AgreementPairs`, `export` |
| Summary | Code frequencies | `Summary`, `export` |
| Codebooks | List, make (empty or a copy), rename, lock, code with, compare and merge codebooks (`MergeCodebooks` shows the conflicts and collects the choices) | `Codebooks`, `CompareCodebooks`, `MergeCodebooks` (query and command), `CreateCodebook`, `RenameCodebook`, `LockCodebook`, `UseCodebook` |
| ExportDialog (dialog over the workspace) | Download codes, workbook, codebook, project bundle | `export` |
| ProjectInfo | Coders, what the columns are for, names in the data without a code, whether units are coded independently, what is left out and bringing it back, where the units come from; adding units from a file (`AddUnits`), and undoing that | `Project`, `CreateNode`, `SetIndependent`, `LeftOut`, `LeaveOut`, `BringBack`, `ImportJob.*` |

**Merge**, **Compare**, **Agreement**, **Summary**, **Codebooks** and **ProjectInfo** take the place
of the unit area inside `Workspace.svelte` (its `shown` state), under the same top bar, so the
filters, page, search and selection are still there on return.

**Which codebook is viewed** is decided in `Workspace.svelte` alone. Compare, Agreement and Summary
have a `CodebookPicker` (shown once there are several codebooks) that calls `app.view`, and say how
many codings it leaves out. Every other screen shows the codebook being edited: mine, or the one
**Edit** on the Codebooks screen chose, until "Back to your codebook" in the panel or until
Codebooks is opened again. `CodebookPanel` names the codebook, hides its editing controls when it is
locked (one can still comment on its codes), and for codings made with another codebook shows
(`CodebookNotices`) the current unit's `Outdated` answer with a button that moves it, and the count
with a button that adds the "Another codebook" filter. Compare's own choices (scope, what to show,
page) last until it is closed. Agreement and Summary send the same request to `query` and to
`export`, so a downloaded CSV answers the question on screen. Downloads go through `download.ts` (a
blob URL on a link with `download`), which the Content-Security-Policy allows. The workspace's
keyboard map is off while any of these screens is shown; Merge has one of its own. Compare,
Agreement and Summary choose their units with the same `ScopePicker`, which `WorkspaceState.scope()`
turns into a core scope: that of the current unit is `shownUnit`. The units of the last merge are
the `done.coded` of §5.6 without those that do not count any more, since the core refuses a scope
with units it does not have. Agreement and Summary only format what their queries return; Agreement
asks for the pairs behind a mean κ when they are opened. Agreement and Compare say with
`LeftOutNote` (`LeftOutIn`) whose codings in their scope are left out. Every row of Compare comes
from one `Compare` query and every button is one command. Editing a consensus sends the whole new
set (`SetConsensus`), read from a one-unit `Compare` query because its row may already have left the
list. When an action removes the row holding the focused button, focus moves to the row that takes
its place; when a whole screen does, to its title (`goOnHere` in `keys.ts`). The code picker is
shared: `CodePicker` is told what it is for, which codes are on, whether nothing applies, and what a
toggle of either does.

**While units are coded independently** (SPEC §4.11), the core gives no answer with what is withheld
(`crates/core/ARCHITECTURE.md` §7.1), so no component has to hide anything. They only say what is
missing: `Withheld` how much others did on a unit, with the way to Compare; Compare, the filter menu,
the merge viewer and the list of what is left out that something is withheld. What would only be
empty is not there: the consensus in the units' table, and the codebook's columns side by side
(`canBeSideBySide`).

Screen switching between the others is a `$state` value in `App.svelte`. Between two of them, while
a project is closed or opened, there is one that only says to wait (`goTo`): a session that is over
cannot be asked anything, so the screen that shows it is gone first. If opening the next one fails,
the home screen says why, and nothing stays open or locked. The value also carries what a
screen has to pass on: the file that a project in this browser was opened with, through the identity
picker to the workspace, which then takes it up; and where a workspace starts that goes on from
another one, after the project was replaced (`Start`): on the same screen, at the same unit, and
with what was added. The unit is passed on by its id, as units can have come before it; what is
remembered in storage is only a position (§6.3). Layout and interaction details are in `SPEC.md`
§3–§9.

### 7.1 Merging

What is new, what conflicts, what is proposed and what comes out is all the core's
(`crates/core/ARCHITECTURE.md` §8). The web app asks, shows and passes on.

- `MergeState` (`WorkspaceState.merge`, one per open project) holds what is kept in this browser
  (§5.6) and the `Review` of it. Everything it does runs one after the other (`next`), so that a file
  that is chosen while another one is read cannot mix with it. `look` runs whenever the screen opens:
  it compares the file with my copy again, but only if I have changed something since. If what is
  kept cannot be read (`unreadable`), it says so each time, until it is discarded or another file
  is chosen.
- `Review` wraps one `Incoming` and must be freed. Its `overview`, `list` and `detail` are queries as
  in §6.1, with a revision of its own that each decision raises. What it keeps itself is the place:
  which list, page and change. A decision can take a change out of the list, for example the name of
  a code whose deletion is taken in; the one now in its place is shown then. Texts count while they
  are typed. A name that cannot be, such as an empty one, takes back what was decided before
  (`write`), and a note that cannot be says why (`note`); the core ignores both.
- `finish` gives the files that come out to `AppSession.replace` (§5.5) and resolves to the project
  opened anew. `App.svelte` begins a new session with it, as the same coder. So what is on the
  screen afterwards was read from storage, and is what the next opening will show.
- `words.ts` is the only place that says what a change is. The components decide nothing by it.
- Files come in through the screen's file input, or are dropped anywhere on the workspace. The window
  prevents what the browser would do with a dropped file: leave the app to show it.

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
| `diff-prev` | `language` (choice) | Unified line diff between `prev`'s value of the same field and this value, from `core.diffLines`; added and removed lines are marked by background and by a `+`/`−` gutter (not by color alone); tokens colored as in `code`. For the first unit of a group, shows the value as `code` with a "first in group" note. The coder can choose to see `code` instead (`WorkspaceState.fullCode`): `FieldName` offers it wherever fields are shown, and `Field` draws it. |

### 8.3 Shiki

`shiki.ts` creates one highlighter with `createHighlighterCore` and
`createJavaScriptRegexEngine` (no WASM regex engine), two bundled themes (light and
dark), and a map from language id to a dynamic import, e.g.
`python: () => import('@shikijs/langs/python')`. Initial languages: Python, Java, C, C++,
C#, JavaScript, TypeScript, Go, Rust, R, SQL, HTML, CSS, JSON, Bash, Markdown. Adding a
language is one line. `codeToTokens` is used; `codeToHtml` is not.

As built:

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
  200 000 characters are not colored ("Too long to color."), and lines of 1 000 characters
  or more are left uncolored (`tokenizeMaxLineLength`): Shiki colors about 200 kB of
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
the chosen renderer). A whole number is written in an `IntegerInput`, which leaves the text alone
while somebody types: an empty field counts as the default, and shows it once it is left.

## 10. Projects and their files

The functions of `session/projects.ts`, all of which work on §4's storage and take §5.1's lock:

- **`addProject`** keeps the files of a new project or of a `.zip`. `project.json` is written last, so
  an interrupted one cannot be opened; it is listed as unfinished, and adding the project again
  starts over. If storage runs out, what was written is deleted again.
- **`importProject`** has the core unpack and check a `.zip` and adds its project. If that is here
  already, it is opened as it is, and the file is handed back to be merged into it.
- **`downloadProject`** saves the bundle from the home screen, where nobody has said who they are, so
  that it names nobody (FORMATS §9). The Export dialog does the same for the open project, and names
  the coder.
- **`removeProject`** deletes the project's directories and its `localStorage` entries, after the home
  screen warned about undownloaded changes.

**What is not downloaded** (`session/downloads.ts`): `localStorage` keeps, per project and coder, a
SHA-256 of their file as last downloaded, or as it was in a `.zip` from somebody else. A dot on
the Export button and its dialog say whether my own file has changed since. Units I add are not in
it, so adding some takes the entry away, and a merged file only counts as having my work if it has
all units. Closing the tab with undownloaded changes prompts, on the home screen too.

**How long the browser keeps them.** The app calls `navigator.storage.persist()`. **Safari may still
delete a site's stored data after seven days without use**; the Export dialog says so in Safari and
recommends downloading at the end of every session. The user agent decides who sees this, since
nothing else reveals it; every browser on iOS counts as Safari.

Requirements: OPFS with `createWritable` (Safari 26+, Firefox 111+).

Checked under Playwright by `e2e/test_platform.py`:

| | Chromium | Firefox | WebKit (Playwright's Linux build) |
|---|---|---|---|
| OPFS `createWritable`: readers see the old content until `close()`, the new content after it, and the old content after `abort()` | yes | yes | **no OPFS at all** |

Playwright's WebKit on Linux (engine version "Safari 26.4") exposes no Storage API and no
File System API: `navigator.storage` and `FileSystemDirectoryHandle` are undefined, on
the main thread and in workers, in ephemeral and persistent contexts. This is a property
of the test build, not of Safari, which ships OPFS. The end-to-end tests therefore run WebKit's
tests on an in-memory stand-in (`e2e/fake_opfs.js`): everything but storage is
WebKit's own. Real storage in Safari, and private windows (which Playwright does not have),
are the manual Safari checklist in `TESTING.md`.

### 10.1 Projects this version cannot open

A project from a newer version, or a damaged one, stays in the list. Its card says why it cannot be
opened. **Download** then packs the files as they are (`packFiles`), without reading them.

## 11. Styling and UI kit

- Every size is in `rem`. The root font size (`app.css`) is 125% of the browser's, which makes
  text and controls that much larger and follows the user's own setting.
- Tailwind v4 through its Vite plugin; design tokens as CSS custom properties; light and
  dark following the system setting with a manual override.
- Dropdowns are the browser's own `<select>`, drawn by the `native-select` utility (`app.css`).
- shadcn-svelte components are added with its CLI and then belong to this repo: only those the app
  uses are there, and of each only the parts it uses. The CLI writes caret ranges into `package.json`
  (and rewrites existing exact versions); pin them exactly again after adding a component.
- Every color comes from five: four theme colors and an accent. `tokens()` in `lib/palette.ts`
  works out the value of each token in `app.css` from them. The four are sorted by luminance: in
  the dark the darkest is the page and the lightest the text, in the light the reverse; the two
  between are surfaces, borders and quiet text. The accent is for main buttons, focus, checked and
  pressed controls and progress. To add a theme, add four colors to `THEMES` in `lib/theme.ts`.
- `bg-accent`, a tint of the accent, is for what is current, chosen or pressed; `bg-muted` is for
  what is only pointed at or set apart. Three colors are fixed but for their contrast: `destructive`
  and `warning` are for text, `attention` marks what differs or needs a look.
- `tokens()` moves a color toward black or white only as far as text needs to meet WCAG AA, on every
  surface it is used on, and the accent as far as controls need (3:1) and, in the light, white text on
  it. `palette.test.ts` checks this for each theme and accent and for thousands of random palettes. So components use tokens
  (`text-warning`, `bg-code`), not fixed colors that only suit one background. Code is shown on
  white or a near-black page, which Shiki's colors are made for.
- `lib/theme.ts` sets the tokens and the `dark` class on the root element before the app is mounted,
  and follows the system setting and other tabs. `Settings` (on the home screen and in the workspace's
  top bar) is where they are chosen.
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
- A code's color is applied with `style:background-color` on its chip; the chip's text is black or
  white, whichever contrasts more (`textOn` in `palette.ts`). Color is never the only carrier of
  meaning: chips always show the code's name.
- Lists and tables are paginated by the core (`page_size`), so no virtual-scrolling
  library is needed.
- An open project fills the window: the bars stay, and what is between them scrolls. It is never
  lower than 28 rem, so in a low window (a small screen at 200% zoom) the page scrolls as a whole.
  What scrolls and has `sr-only` text in it is `relative`: that text is positioned, and would
  lengthen the page.

## 12. Security-relevant rules

Summarized here because they constrain everyday UI work; the reasoning is in
[`/SECURITY.md`](../SECURITY.md).

- `index.html` carries the Content-Security-Policy; do not add inline scripts, external
  hosts, analytics, fonts or icons from a CDN.
- No `{@html}`, `innerHTML`, `eval` or `new Function` with data. Trusted Types make the
  browser refuse them (`lib/trusted-types.ts`); a new library may need this checked.
- Files chosen by the user are handed to the core as bytes; the UI does not parse them.
- The app never asks for access to files or folders; it gets the ones the user chooses.
- Downloads are created from bytes the core produced, with a fixed MIME type and a file
  name the core supplies.

## 13. Browser support

| Browser | Notes |
|---|---|
| Chrome, Edge (desktop, current) | |
| Firefox 111+ | |
| Safari 26+ | Seven-day storage deletion risk (§10) |
| Mobile browsers | Not supported |

## 14. Testing

### 14.1 Vitest (`web/tests`)

Run in Node against the real WASM core (loaded from `pkg/` with `initSync`).

- `ProjectStore` against an in-memory fake of the directory-handle API subset (`fake-fs.ts`).
- The projects of the browser on the same fake (`browser.ts`): adding, opening in one tab at a time,
  damaged and interrupted ones, removing; what counts as downloaded; a browser that refuses
  `localStorage`.
- A session from its beginning to its end (`app-session.test.ts`): what is saved and asked about when
  the page is left, and what is remembered after a replacement that failed.
- Replacing a project (`replacing.test.ts`): the browser is closed after every single change to its
  files, or refuses every single write, and the project is as before or as after. Earlier states, and
  the file being merged.
- The saver with fake timers: delays, changes during a write, retry after a failed write.
- The core wrapper: error conversion, fatal handling, nothing called after a trap.
- What the merge viewer says (`merge-words.test.ts`), for changes the core found between two copies.
- The merge one is at (`merge-state.test.ts`): every file is let go of once, whatever happens while
  it is read; what is kept but damaged; what counts as decided.
- Where a coder is among the units (`walk.test.ts`), and the file that units are made from
  (`import-source.test.ts`): the last thing one does counts.
- Renderer registry: unique ids, valid option specs. The highlighter: made and loaded once, and
  again after that failed (`highlight.test.ts`).
- The look (`theme.test.ts`, `palette.test.ts`) and the small modules (`helpers.test.ts`).
- The default Trusted Types policy: passes paneforge's cursor rules and nothing else.

### 14.2 End-to-end (`/e2e`, pytest-playwright)

The app is built and served with `vite preview`. **No native file dialog is ever opened:**
projects are created in the browser, files go in through the file inputs and come out as
downloads. Tests seed and inspect the project the browser keeps with `page.evaluate`. Two
coders in one browser take turns; two people each have a browser context of their own (the
`new_browser` fixture) and pass `.zip` files.

Scenarios:

- create a project from each fixture source file and importer, with every kind of option
  (`test_importers.py`);
- code units in each layout; bulk apply; comments and flags; search and highlighting;
- codebook: create, rename, recolor, move, reorder, delete, restore, merge, unmerge;
- codebooks: copy, edit a copy, switch to it and review what waits, lock and unlock, what
  changed, merge two copies with a conflict (`test_codebooks.py`);
- a project is refused in a second tab; switching identity;
- injected `createWritable` failures raise and clear the "Not saved" banner, and the project
  downloaded meanwhile has the changes;
- compare and consensus; everybody starting one at a time with the disagreements, as a project
  can say (`test_starting_filters.py`); agreement numbers equal the fixtures;
  every export equals its golden file (via Playwright's download API);
- projects as files, and projects in the browser (`test_project_file.py`);
- merging: with two clicks, with conflicts by keyboard, finished later, undone, refused, dropped,
  when storage fails (`test_merge.py`); every way to decide (`test_deciding.py`); a whole study by
  three people (`test_study.py`);
- leaving a project at a bad moment: right after typing, twice, with unsaved changes, or while
  another tab takes it (`test_leaving.py`).

All of it runs in Chromium, Firefox and WebKit; WebKit on a stand-in for OPFS (§10).

Every end-to-end test also fails automatically if any page of its context logs a
console error, throws, violates the Content-Security-Policy (recorded through
`securitypolicyviolation` events) or requests another origin (SECURITY.md §6.2). This
was confirmed to catch each kind of problem in all three browsers. Tests that provoke a
violation on purpose carry the `expects_violations` marker.

`test_accessibility.py` runs axe-core on every screen and dialog in both themes; `test_security.py`
tries to get past the policy in all three browsers.

### 14.3 By hand

Safari's own storage cannot be automated (§10): `TESTING.md` has a checklist.
