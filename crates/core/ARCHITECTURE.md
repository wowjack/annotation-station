# Core — architecture

> **Status:** everything here is implemented (version 3.0.0).
> Read the system overview in [`/ARCHITECTURE.md`](../../ARCHITECTURE.md) first. File
> formats and merge rules are normative in [`/docs/FORMATS.md`](../../docs/FORMATS.md);
> user-visible behavior is in [`/docs/SPEC.md`](../../docs/SPEC.md). This document says
> how the core is organized so that it implements them.

## 1. Purpose and boundary

`annotation-station-core` is a Rust library that owns **all domain logic**: parsing
source files, the in-memory project, merging coder files, applying user commands,
computing pages of units, agreement statistics, summaries and exports.

It does **no I/O**. Bytes come in, bytes and data structures go out. Whoever embeds the
core (today the web app through `crates/wasm`; later a Tauri shell or a command-line
tool) performs the actual reading and writing.

`crates/wasm` is a second, tiny crate that exposes the core through `wasm-bindgen`. It
contains no logic: it converts JSON strings and byte slices to core types and back.

## 2. Hard constraints

1. **No I/O, no ambient authority.** No file system, network, clock, randomness or
   environment access. Time (`now_ms`) and entropy (16 bytes) are parameters.
2. **Deterministic.** Same inputs, same outputs, byte for byte. Maps are `BTreeMap`;
   nothing depends on hash iteration order.
3. **External data never panics the core.** Source files, coder files, bundles and JSON
   requests are untrusted: every failure is a returned error or report. No `unwrap`,
   `expect`, indexing or unchecked arithmetic on data derived from them. Tree traversals
   are iterative so a hostile nesting depth cannot overflow the stack.
4. **A panic is a bug**, and is treated as fatal by the embedder (§15).
5. `cargo clippy --all-targets -- -D warnings` passes; no `unsafe`.

## 3. Module map

```
crates/core/src/
├─ lib.rs
├─ error.rs            CoreError, error codes
├─ hash.rs             FNV-1a, for ids and orders that must never change
├─ ids.rs              id newtypes, patterns, generation from entropy, coder-id slugs
├─ model.rs            Unit, Dataset, Reg<T>, stamps
├─ options.rs          option forms (OptionSpec, Options) and checking answers (resolve)
├─ format/
│  ├─ mod.rs           format/version check, strict parsing of the current version, ProjectFile
│  ├─ version.rs       FormatVersion, FORMAT_VERSION (§4.1)
│  ├─ json.rs          how a file is laid out, maps that reject repeated keys
│  ├─ registers.rs     what a coder's file is made of: reading, joining and going through registers
│  ├─ project.rs       project.json        (strict parse, write)
│  ├─ batch.rs         data/<batch>.json   (strict parse, write)
│  ├─ coder.rs         coder file          (strict parse + validation, canonical writer, join)
│  ├─ export.rs        export.json         (strict parse, write): who made a bundle, and when
│  └─ codebook_file.rs codebook file       (parse, write)
├─ data.rs             Data: every batch of units, and which units count
├─ setup.rs            what the columns are for: Setup and its rules
├─ codes_column.rs     the codes a column lists, as one more coder
├─ merge/
│  ├─ mod.rs           Effective: the effective state, and what can be asked of it
│  ├─ build.rs         making it from coder documents, one function per rule of FORMATS §5
│  └─ winner.rs        which of several coders' registers counts
├─ incoming/           taking in another copy of the project (§8.1)
│  ├─ mod.rs           Incoming: what is new in it, by what I decide, and what comes out
│  ├─ registers.rs     what two copies know of each other, register by register
│  ├─ decisions.rs     what a change is about, what was decided about it, what becomes of it
│  ├─ settings.rs      what the columns are for, independent coding
│  ├─ units.rs         imports and units
│  ├─ books.rs         codebooks as a whole, and what was agreed on with them
│  ├─ reading.rs       one codebook as both copies have it
│  ├─ nodes.rs         its codes and groups: changes that depend on each other, those made twice
│  ├─ work.rs          coders, their codings, flags and comments
│  ├─ same.rs          which new codes and groups may be the same as one of mine
│  └─ show/            what there is to see of a merge
│     ├─ mod.rs        how much is new of what, and the changes as they are listed
│     ├─ tree.rs       codebooks with the codes and groups of both copies
│     ├─ value.rs      what each copy says of something
│     └─ detail.rs     one change in full
├─ codebooks.rs        moving codes between codebooks, what changed, merging two codebooks
├─ project.rs          Project: every file of a project, read and written as a whole
├─ session.rs          Session: a project opened by one coder: identity, clock, revision
├─ comments.rs         the comments on a unit, code or group, as threads
├─ recheck.rs          what a coder learned since they coded a unit, and which units that is about
├─ command/
│  ├─ mod.rs           Command, Plan and Write; applying writes to my document
│  ├─ coding.rs        codes, consensus, flags, saying that codes are still right
│  ├─ comments.rs      comments on units, codes and groups
│  ├─ nodes.rs         codes and groups of the codebook
│  ├─ books.rs         codebooks as a whole
│  └─ left_out.rs      leaving work and data out, and bringing it back
├─ query/
│  ├─ mod.rs           Query, QueryResult and which function answers each
│  ├─ project.rs       the project, its coders and what needs attention
│  ├─ codebook.rs      codebooks: the tree, the trash, all of them, what a node is used for
│  ├─ page.rs          the units of a view
│  ├─ compare.rs       coders beside each other, agreement
│  ├─ left_out.rs      what is left out, by whom and when
│  └─ recheck.rs       what to look at again, and why
├─ view/
│  ├─ mod.rs           View, filters, orders, scopes and their rules
│  ├─ engine.rs        filtering, grouping, sorting, paging, filters in words
│  ├─ place.rs         where a unit is in the groups, and what is beside it
│  └─ natural.rs       natural sort
├─ agreement.rs        percent agreement, Cohen, Fleiss, Krippendorff
├─ summary.rs          code frequencies with group roll-ups
├─ diff.rs             what changed between two texts
├─ import/
│  ├─ mod.rs           Importer trait, registry, ImportJob, Preview
│  ├─ adding.rs        adding the units of a file to a project (§11.5)
│  ├─ tabular.rs       CSV / TSV / XLSX → raw tables
│  ├─ table.rs         what the table importers share: headers, row ids, limits, forms
│  ├─ long_table.rs
│  ├─ wide_table.rs
│  └─ sheet_per_group.rs
└─ export/
   ├─ mod.rs           ExportRequest; the rows of every export
   ├─ csv.rs           rows → CSV
   ├─ xlsx.rs          rows → workbook
   └─ bundle.rs        project .zip pack / unpack

crates/wasm/src/lib.rs  wasm-bindgen surface (§5.3)
crates/bench/           a synthetic project at the design target, timed in WASM (§18)
```

Dependency direction is one way: `format` and `model` know nothing of `session`;
`merge` depends on `format`; `codebooks` depends on `merge`; `session` depends on `merge` and
`command`; `incoming` depends on all of these, and nothing in the core on it; `query`
depends on `session`, `view`, `agreement`, `summary`; `project` depends only on `format` and
`data`; `data` depends on `format::batch` and `merge::winner`; `format::coder` checks a coder's
file against `data`; `comments` depends on `merge`, and both
`command` and `query` use it, as does `recheck`, which `incoming` uses, too; `export` is like `query`
and uses it, so that a file holds the figures the screen shows. The importers depend only on `model`,
`format` and `options`; `import/adding.rs` also depends on `session`. `options` depends
only on `error`, so `format` (which records import options) and `setup`
(renderer options) can use it. `codes_column` depends on `merge` and `setup`; the session adds
its coder after each rebuild.

## 4. Core data types

```rust
pub struct Reg<T> { pub c: CopyNumber, pub t: u64, pub v: T }  // FORMATS §1.4
pub struct Stamp  { pub t: u64, pub copy: CopyNumber }         // when, and in which of my copies

pub struct Unit    { pub id: UnitId, pub values: Vec<String> } // aligned with Dataset::fields
pub struct Dataset { pub fields: Vec<String>, pub units: Vec<Unit> /* + id → index */ }

pub struct Batch   { pub id: BatchId, pub added: u64, pub by: Option<CoderId>, pub import: ImportRecipe,
                     pub dataset: Arc<Dataset>, .. }           // one data file, FORMATS §3
pub struct Data    { /* the batches, oldest first, and the union of their units */ }  // FORMATS §5.11

/// What a coding or a consensus says: codes, none of them where nothing applies, or nothing.
pub type Coding = Option<CodeSet>;

pub struct CoderDoc {                                          // one coder file, FORMATS §4
    pub project: ProjectId, pub coder: CoderId, pub name: Reg<String>,
    pub copies: BTreeMap<CopyNumber, u64>,                     // what it has from each of their copies
    // Personal: the codebook I code with, my work on units, my comments on codes, and when I
    // learned of changes of codes and units.
    pub uses: Option<Reg<CodebookId>>,
    pub units: BTreeMap<UnitId, UnitRegs>,
    pub code_comments: BTreeMap<NodeId, BTreeMap<CommentId, Reg<Comment>>>,
    pub noticed: BTreeMap<CodeId, BTreeMap<Part, Reg<u64>>>,
    // Shared, about the project: the last writer of each counts for everybody.
    pub setup: Option<Reg<Setup>>,
    pub independent: Option<Reg<bool>>,
    pub rows: BTreeMap<UnitId, Reg<RowVersion>>,               // which batch's version, and if it counts
    pub batches: BTreeMap<BatchId, Reg<bool>>,
    pub left_out: BTreeMap<CoderId, LeftOutRegs>,
    // Shared, about codebooks.
    pub codebooks: BTreeMap<CodebookId, CodebookRegs>,
}
// UnitRegs, LeftOutRegs and CodebookRegs hold the registers of FORMATS §4 under the same names,
// each as an `Option<Reg<…>>` or a map of `Reg<…>`. NodeRegs is a map from `Part`, the name of the
// register, to a register of what it says, a `Said`.

pub struct Effective {                                         // FORMATS §5, rebuilt on every change
    pub codebook: CodebookId,                                  // the codebook it is seen through
    pub books: BTreeMap<CodebookId, Book>,                     // every codebook: name, from, made, lock, deletion
    pub coders: BTreeMap<CoderId, CoderState>,                 // name, codes per unit (resolved), units
                                                               // coded with other codebooks, comments, flags,
                                                               // and what of all that is left out
    pub nodes: BTreeMap<NodeId, Node>, pub roots: Vec<NodeId>, // displayed parents, order, colors
    pub resolved: BTreeMap<CodeId, Option<CodeId>>,            // what each code counts as
    pub trash: Vec<Deletion>,                                  // deleted nodes, each with what went with it
    pub merged: BTreeMap<NodeId, NodeId>,                      // accepted merge links, of codes and of groups
    pub setup: Option<Won<Setup>>,                             // the winning register, who wrote it and when
    pub independent: Option<Won<bool>>,                        // the same
    pub column: Option<ColumnState>,                           // the codes column's coder, and names without a code
    pub consensus: BTreeMap<UnitId, Won<BTreeSet<CodeId>>>,    // resolved
    pub flags: Vec<StateFlag>,                                 // cycles, unknown codes, clock warnings …
    pub regs: BTreeMap<NodeId, BTreeMap<Part, Won<Said>>>, ..  // the winning registers of the codebook
}
```

In a `CoderState` and in the consensus, a unit with an empty set of codes is one where nothing
applies; a unit without an entry is not coded, or has no consensus. Writes mirror the documents:
a `Write` to a codebook is a `BookWrite`, one to a node in it a `Said`, so every write says where
it goes.

`Setup` and `Filter` are specified in `SPEC.md` §6. A `View` is what one coder looks at:
`{ filters, group_by, order, page_size }`. It is only ever part of a query, never stored.

### 4.1 File versions

`FORMAT_VERSION` is what this build writes (FORMATS §1.2); a unit test holds it to the app's
version (`docs/VERSIONING.md`). `format::parse_versioned` checks the header before anything else:
a file from a newer version, or one older than its kind's oldest (`OLDEST_PROJECT`; any version for
a codebook file), is refused with a code of its own. Everything between is parsed straight into the
current shape, so a version that changes a shape must raise the oldest or add a conversion.

## 5. Session

### 5.1 Responsibilities

A `Project` is every file of a project, parsed and checked. `Project::read` takes all of them or
none (FORMATS §5.1), and an error names the file; `files()` gives them back in canonical form.

A `Session` holds one project **as seen by one coder**: the effective state, the stamp clock and a
revision counter come on top. What the coder does changes their own document in it, and nothing
else ever does. Switching coder means dropping the session and opening a new one.

### 5.2 API

```rust
impl Session {
    /// Opens a project from all of its files. `now_ms` is for the clock-ahead warning.
    pub fn open(files: &[ProjectFile], now_ms: u64) -> Result<Session, CoreError>;
    pub fn new(project: Project, now_ms: u64) -> Session;

    /// Choose who "I" am: an existing coder, or a new one (id is generated from the
    /// name and entropy, and checked against known coder ids). Once per session.
    pub fn set_identity(&mut self, who: Identity, now_ms: u64, entropy: [u8; 16])
        -> Result<CoderId, CoreError>;
    /// Which of my copies of the project this is: 0 for a new coder; the number given with an
    /// existing one, or a new one if there was none.
    pub fn copy(&self) -> CopyNumber;

    /// Apply one user action as the current coder. One stamp per call.
    pub fn execute(&mut self, command: Command, now_ms: u64, entropy: [u8; 16])
        -> Result<Executed, CoreError>;

    /// Pure read.
    pub fn query(&self, query: &Query) -> Result<QueryResult, CoreError>;

    /// See the state through another codebook (`None`: the one I code with). Queries and
    /// node-editing commands then use it; applying codes is refused meanwhile.
    pub fn set_viewing(&mut self, codebook: Option<CodebookId>) -> Result<(), CoreError>;

    /// The current coder's file, to be written after a command (FORMATS §6).
    pub fn own_file(&self) -> Option<ProjectFile>;
    /// Every file, with what was done since the project was opened.
    pub fn project(&self) -> &Project;

    /// Increases whenever a call changed anything observable through `query`.
    pub fn revision(&self) -> u64;
}
```

Rules the implementation must keep:

- **A session only ever changes the document of its own coder.** Everybody else's stays as it was
  read, and a project with a file that cannot be read has no session at all.
- `dataset()` has the units that count (FORMATS §5.11), and every query and command sees only
  those. It is put together again only when somebody's `rows` or `batches` change.
- The stamp clock is `max` over every stamp in the project plus every stamp issued (FORMATS §1.4).
- After every mutating call the effective state is rebuilt from scratch and `revision`
  increases. A full rebuild is the design; incremental update is a non-goal at this
  scale (§18). So are the units that I should look at again (§8.2).

### 5.3 The WASM surface

`crates/wasm` exports a few classes and free functions. Structured values cross the
boundary as **JSON strings**; file contents cross as **byte arrays**.

| Export | Maps to |
|---|---|
| `Session.open(files: ProjectFiles, nowMs)` | `Session::open` |
| `session.setIdentity(json, nowMs, entropy) → string`, `session.copyNumber() → number` | `set_identity`, `copy` |
| `session.execute(json, nowMs, entropy) → string` | `execute` → `Executed` JSON |
| `session.query(json) → string` | `query` → `QueryResult` JSON |
| `session.ownFile() → ProjectFiles` (none before an identity is chosen), `session.revision() → number` | same |
| `session.setViewing(id)` (`""` for my own codebook) | `set_viewing` |
| `session.files() → ProjectFiles` | `project().files()` |
| `session.export(json) → ExportedFile` (`name()`, `mime()`, `bytes()`) | `export::run`: every export, the bundle included |
| `importers() → string` | importer registry listing |
| `new ImportJob()`, `.addFile(name, bytes)`, `.options(importer, chosenJson) → string`, `.preview(importer, chosenJson) → string`, `.createProject(importer, chosenJson, name, setupJson, nowMs, entropy) → ProjectFiles` | `import::*` |
| `.optionsLike(importer, answersJson) → string`, `.compare(session, importer, chosenJson) → string`, `.addTo(session, importer, chosenJson, howJson, nowMs, entropy) → ProjectFiles` | the same job, for units that are added to the session's project (§11.5) |
| `Incoming.open(session, zip, decisionsJson)`, `.overview(nowMs)`, `.list(filterJson, page)`, `.detail(aboutJson)`, `.decisions()` → string, `.decide(whichJson, choiceJson)`, `.note(onJson, text)`, `.accept(nowMs, entropy) → Merged` (`files() → ProjectFiles`, `coded() → string`) | `incoming::Incoming` (§8.1) |
| `unpackBundle(bytes) → ProjectFiles` | `export::bundle::unpack`, which checks them all |
| `new ProjectFiles()`, `.add(path, bytes)`, `.zip() → Uint8Array` | files to open; `export::bundle::pack_as_is`: files as they are, unread, for a project this version cannot open |
| `diffLines(old, new) → string`, `diffWords(old, new) → string` | `diff::lines`, `diff::words` |

`ProjectFiles` exposes `len()`, `path(i)`, `bytes(i)`; the session also exposes `projectId()`.
Times cross as JavaScript numbers and must be whole, non-negative and below 2^53; entropy must be
16 bytes; anything else is an `invalid_request` error, as is a malformed JSON request.
The panic hook is installed by the module's start function. Debug builds also export
`panicForTest` (cargo feature `test-hooks`) so the web tests can check the fatal path;
release builds never do.

Every request and response type derives `serde` traits and, behind the `typegen`
feature, `ts_rs::TS`; `just gen` writes the TypeScript declarations into
`web/src/lib/core/types.ts`. Errors are returned as `Err(JsError)` whose message is the
JSON of a `CoreError { code, message, detail }`.

Because values cross as JSON, `just gen` sets `TS_RS_LARGE_INT=number`: 64-bit integers
are declared as `number`, not ts-rs's default `bigint` (which `JSON.parse` never
produces). Every integer that crosses must therefore stay below 2^53; stamps do
(FORMATS §1.4).

## 6. Commands

One command = one user action = one stamp. A command either applies completely or
returns an error and changes nothing.

| Command | Parameters | Rejected when | Writes (in the current coder's document) |
|---|---|---|---|
| `SetCodes` | `units[]`, `add[]`, `remove[]` | unknown unit; an `add` code is not a live code | For each unit: `codes` := stored set ∪ `add`, minus `remove` and minus stored ids that resolve to a removed code. Deleted codes in the stored set are left alone. Without its last code it becomes `null`; where nothing applied, it stays `[]`. |
| `SetNothingApplies` | `units[]`, `on` | unknown unit | On: `codes := []` for each unit without codes of mine, in any codebook. Off: `codes := null` for each unit where nothing applies. The others are left alone. |
| `SetChecked` | `units[]`, `on` | unknown unit | On: `checked := true` for each unit that is to re-check. Off: `checked := false` for each that would be without what was said last. The others are left alone, and `affected` counts those that are not |
| `AddComment` | `on`: a `unit`, or a `node` of the codebook, also one that is deleted, merged or in a locked codebook; `text`; `reply_to?` | unknown unit or node; empty or too long; `reply_to` is no comment there, or a deleted one | `comments[id]` of the unit, or `code_comments[node][id]`, on a fresh comment id, `posted` := the stamp; a reply to a reply answers its thread's first comment, and a reply to what was said about a code merged into this one is on that code. Returns the id. |
| `EditComment` | `comment`, `text` | not one of my comments, or deleted; empty or too long | its `text` |
| `DeleteComment` | `comment` | not one of my comments, or deleted | its `text := ""`, `deleted := true` |
| `SetDiscuss` | `unit`, `on` | unknown unit | `discuss` |
| `CreateNode` | `kind`, `name`, `parent?`, `color?`, `description?` | parent not a live group; invalid name | `name`, `parent` (and `color`, `description` if given) on a fresh id. Returns the id. Does **not** touch the parent's `children` list. |
| `EditNode` | `id`, `name?`, `description?`, `color?` | node not live | the given registers. If a code gets a new name and the codes column lists the old one, also `setup`, with the old name in `codes.names` |
| `MoveNode` | `id`, `parent?`, `before?` | node not live; parent not a live group; parent is the node or beneath it; `before` not a displayed child of parent | `parent` if it changes; the destination's `children` (or `root_children`) := its displayed children with the node placed before `before`, or last, whenever that differs from the displayed order **or `parent` is written** (unlisted siblings are ordered by their `parent` stamp, which the write changes). If the node's old link was part of a cycle whose newest link was cancelled, that cancelled node is pinned with `parent := null` (and the top-level order) so it does not move (see below). |
| `DeleteNode` | `id` | node not live | `deleted := true` on the node, on every node beneath it in the displayed tree, and on every code merged into any of them |
| `RestoreNode` | `id` | node not deleted | `deleted := false` on every node of its entry in the trash: those deleted with the same `(stamp, coder)` that were in the same node or merged into it |
| `MergeNode` | `from`, `into` | either is not live; same node; one is a code and the other a group | `from.merged_into := into`. For a group also `into`'s `children` := those it has and those of `from`; and if `into` is beneath `from`, its `parent` := that of `from`, right after it in the order there |
| `UnmergeNode` | `id` | no accepted merge link | `merged_into := null`; a node whose merge in the same cycle was cancelled gets `merged_into := null` too (see below). If the group it was in is now inside something that comes back to it, its `parent` := that of the node it was merged into, right after it in the order there |
| `PutSetup` | `setup` | invalid setup; unknown field | the `setup` register, if it differs |
| `SetIndependent` | `on` | — | the `independent` register, if it differs |
| `SetConsensus` | `units[]`, `codes[]` or `null` | unknown unit, or one that is withheld from me (§7.1); a code is not a live code | `consensus[unit] := codes` for each unit whose displayed consensus differs (`[]`: nothing applies; `null` clears it) |
| `AcceptCoder` | `units[]`, `coder` | unknown unit or coder; a unit that is withheld from me | `consensus[unit] :=` that coder's resolved set, for each unit they have coded and whose consensus differs |
| `AcceptUnanimous` | `scope` | invalid filter or unknown unit in the scope | `consensus[unit] :=` the common set, for each unit in scope that at least two coders have coded, all of them with identical sets, and whose consensus differs (`Effective::unanimous`). An existing different consensus is replaced. Units that are withheld from me are passed over. `affected` is the count. |
| `SetName` | `name` | invalid name | `name` |
| `LeaveOut` | `what`: a `coder`; `codings` of a coder on `units[]`; `comments[]` of a coder; `units[]`; a `batch` | unknown coder, unit, comment or batch | `left_out[coder]`: `all`, or `units[u]` or `comments[id]` for each, := the stamp of the last thing that counts there; for units, `rows[u]` := the version they have, not counting; for a batch, `batches[id] := false`. What is left out already stays as it is. `affected`: units and comments that no longer count |
| `BringBack` | the same | the same; codings or comments of a coder whose work is left out as a whole; a unit no batch that counts has | the same registers := `0`, or counting again |
| `ImportCodebook` | `file`: the codebook file's text | invalid file | For every node `name`, `parent` (and `color`, `description` if it has them) on a fresh id; `children` of every group that has some; `root_children` := the displayed top level plus the new nodes. Returns the ids. |
| `CreateCodebook` | `name`, `from?` | invalid name; unknown or deleted `from` | On a fresh codebook id: `name`, `from`, and with `from` a copy of its live nodes' registers with their stamps (FORMATS §4.6). Returns the id. |
| `RenameCodebook` | `codebook`, `name` | unknown, deleted or locked codebook; invalid name | its `name` |
| `LockCodebook` | `codebook`, `locked` | unknown or deleted codebook | its `locked`, if it differs |
| `DeleteCodebook` | `codebook` | the first codebook; the one I code with; unknown or locked codebook | its `deleted := true`, unless it is |
| `RestoreCodebook` | `codebook` | unknown codebook | its `deleted := false`, if it is deleted |
| `UseCodebook` | `codebook` | unknown or deleted codebook | `uses`; and for each of my codings made with another codebook that moves over without dropping a code (FORMATS §5.9), `codes` and `codebook` with the new one. `affected` is the number moved. |
| `MergeCodebooks` | `a`, `b`, `name`, `choices[]` | unknown or deleted codebook; `a` = `b`; a conflict without a choice, or a choice for none | A fresh codebook with `name`, `from := [a, b]` and the merged registers (FORMATS §5.10). Returns the id. |

**My codes on a unit where they are left out** are none, for every command: coding the unit again
starts from nothing (FORMATS §5.12).

**What one learns by a command** (FORMATS §5.13) is written with the same stamp. A command that
changes a code of the codebook that I code with writes for which code and kind of change
(`Plan::noticed`). `UseCodebook` compares the two codebooks, and `LeaveOut` and `BringBack` the
values of units that I have coded.

**Which codebook a command writes to.** Node, order and consensus registers go to the
codebook the session is viewing (§5.2). Every command that writes node or order registers
(`CreateNode` to `UnmergeNode`, and `ImportCodebook`) is refused with `locked` if that codebook
is locked; consensus is not locked. `SetCodes` and `SetNothingApplies` write `codes` with
`codebook` := the one I code with, and are refused while another one is viewed. `SetCodes` first
moves a stored coding made with another codebook to mine (dropping what does not come through),
then changes it.

`Executed` = `{ revision, created: [ids] , affected: number }`. Commands cross the
boundary as JSON tagged by `"command"` (`{"command": "set_codes", …}`); unknown members
are rejected. A command that would change nothing (editing a comment to its current text,
adding a code a unit already has) writes no register, uses no stamp and leaves the
revision unchanged. So accepting a consensus that already stands keeps the name of whoever
set it. Rejections carry the codes of §15 (`unknown_unit`, `not_live`,
`would_cycle`, `invalid_request`).

All nodes of one import carry the same stamp, so unlike `CreateNode` it must write the
order lists. Their ids count up from the one the entropy gives (`ids::nth`).

A command is refused (`limit_exceeded`) if my coder file would then break a limit of FORMATS §1.6:
such a file could be written but never read back.

`command::plan` turns a command into a *plan* of register writes by a pure function of the
current state, then applies the plan with one stamp. Validation therefore cannot leave
a command half applied.

A local command can never create a parent cycle or a merge cycle through a link it
writes (the preconditions forbid it); cycles arise only from concurrent edits and are
resolved by FORMATS §5.4. (Restoring a node can bring back a cycle that existed before
it was deleted, together with its flag.)

**Only what you move moves.** When concurrent edits form a cycle, rule 4 (or 6) cancels
its newest link and flags that node. Changing *another* link of the same cycle breaks
the cycle, and the cancelled link would come back into effect: moving the inner group
out of a crossed pair of moves would put the flagged group inside it, and unmerging one
side of a crossed merge would merge the other way. Merging or unmerging a group changes the links
of everything in it. `MoveNode`, `MergeNode` and `UnmergeNode` therefore also write the flagged
node's link where it is shown (top level, or not merged), found with
`Effective::cancelled_in_cycle_with`.

## 7. Queries

| Query | Parameters | Result |
|---|---|---|
| `Project` (M2) | — | name, the batches with their import recipes and who left them out, fields, unit count, units somebody has coded, codes in the codebook, coders (id, name, units coded, units whose codes are left out, the column if it is the codes column's), setup with who changed it and when, names in the codes column without a code, whether units are coded independently with who said so last and when, how many units I should look at again, current identity, state flags |
| `Codebook` (M2) | — | displayed tree, depth first (id, kind, name, description, color, own color, displayed parent, depth, per-coder counts of units — for a group, units with any code beneath it, each once —, how many comments there are on it, and flags: duplicate name, unknown code, cycle cancelled, missing parent), the units on which nothing applies per coder, trash (deletion events with their topmost nodes) and merged codes with their targets, each with its comments |
| `Page` | `view`, `keep[]?`, `page` | total units, total pages, the page's units in order with group keys; per unit: fields, each coder's resolved codes, consensus, comments in threads (FORMATS §5.5; `CommentInfo`: id, author, text, thread, posted, edited, deleted, left out), discuss flags, my codes if they are left out and who left them out, what changed since I coded it (as in `Recheck`), `prev` / `next` unit id within its group; the filters in words. While units are coded independently: of the codes, comments and flags only mine, no consensus, and how much others did (§7.1) |
| `Locate` | `view`, `keep[]?`, `unit` | page number and position of a unit, or none if it does not match and is not kept |
| `Place` | `view`, `within`, `keep`, `unit` | at each level of the groups, and for the unit: its value, its place, and where the previous and next one lead; units coded; the next uncoded unit |
| `Beside` | the same, and `level` | every group (or unit) beside the current one at that level, with units and units coded |
| `Select` | `view`, `keep[]?` | the ids of all units shown, for "Select all" |
| `Values` | `view`, `field` | the field's values among the view's units, in natural order, with counts. To offer the alternatives to a filter, the caller leaves that filter out |
| `Compare` | `view`, `scope`, `show: all \| disagreements \| unresolved`, `page` | units in scope, units withheld and units listed; the page's units as in `Page`, each with a disagreement flag; how many units `AcceptUnanimous` would set in this scope, and how many of those have a different consensus now |
| `Agreement` | `scope`, `coders[]?` (everyone who coded a unit in scope if left out) | §9; rejected for fewer than two coders |
| `AgreementPairs` | `scope`, `coders[]?`, `code` | Cohen's κ of one code for every pair of coders, each with the units both coded |
| `Summary` | `scope`, `source: coder \| consensus`, `by_field?` | §12 |
| `Selection` | `units[]` | how many of them carry each code in my coding, how many have codes of mine at all, and on how many nothing applies |
| `Diff` | `old`, `new` | §14 |
| `Codebooks` | — | every codebook, oldest first (id, name, where it came from, who made it and when, locked and who last locked or unlocked it and when, its codes, who codes with it, codings made with it, unknown); mine; the one viewed |
| `CompareCodebooks` | `old`, `new` | the changes (`codebooks::compare`): added, deleted, merged, unmerged, renamed, described, recolored, moved |
| `MergeCodebooks` | `a`, `b`, `choices[]?` | what a merge would give: conflicts still to choose, nodes, additions and changes taken from each side |
| `NodeComments` | `id` | the comments on a node of the codebook, wherever it is, and on what is merged into it: threads as in `Page`, each saying which node it was written about if that is merged into this one |
| `Outdated` | `unit` | if I coded it with another codebook than mine: that codebook, and for each code what it becomes in mine, or nothing |
| `Recheck` | — | the units that I should look at again; each change of a code since I coded them, the last that I learned of first, with who made it, when, and how many of the units it is about; how many of them have other values |
| `LeftOut` | — | everything that is left out, newest first: one entry per action and kind of work, with who left it out and when, and what `BringBack` needs. What only comes back with another entry is not listed. Codes, flags and texts that are withheld from me are not given (§7.1) |
| `LeftOutIn` | `scope` | how many codings of each coder in scope, made with the codebook viewed, are left out |

`Project` also has the codebook viewed, mine, how many codings were made with other codebooks and
so do not show, and how many of mine wait for review; `Codebook` has the codebook, whether
it is locked and whether it is mine.

`scope` = `All` \| `View { view }` \| `Units { ids }`.

For the scopes `All` and `Units`, the order, groups, page size and `prev`/`next` of a
comparison come from `view` without its filters, so `diff-prev` compares a selected unit
with its real predecessor, selected or not. A `View` scope brings its own
view, and shows what that view shows. `Compare` pages by its `view`'s
`page_size`, and a page past the end gives the last one (rows leave the list as they are
resolved). Scopes are evaluated in one place, `view::engine::scope_units`.

`keep` names units that are shown whether or not they match: those on the screen, so that
coding one does not take it away (SPEC §4.9). They keep their place in the order.

### 7.1 What is withheld

While units are coded independently (SPEC §4.11), what others said about a unit is withheld from me
until I have coded it, which `Effective::withholds` says for all answers. They are made
without it, so whoever shows them cannot tell it by mistake:

- `Page` never has others' work then, only `Withheld`: how many coded the unit, how many comments
  there are, and whether I can compare. `Compare` passes over what is withheld and counts it.
- Filters about what others said do not match such a unit, whichever way round they ask
  (`view/engine.rs`).
- `LeftOut` gives `withheld` instead of codes, and no text. In a merge, `Value::Withheld` stands for
  what another coder's coding or comment says, and for a consensus that does not have to be decided.
  There, `Incoming::withholds` says so, since the setting can also come in with the file.
- Commands that set a consensus are refused for such units, or pass over them.

Figures and exports are not withheld. A property test (`what_is_withheld_is_told_nowhere`) changes
at random what others said about units that I have not coded, and expects the same answers.

## 8. Effective state (`merge/`)

The rules are FORMATS §5. Implementation notes:

- `join(a, b)` over two documents of one coder is a field-wise maximum by
  `(t, c, canonical bytes of v)`.
- Shared winners are a single pass over all coders' documents keeping the maximum by
  `(t, coder id)`: the session joins every coder's documents first, so the coder id is
  unique and values never have to break a tie across coders.
- Parent links and merge links each form a functional graph (≤ 1 outgoing edge per
  node). Cycles are found with the standard three-color walk, iteratively; in each
  cycle the edge with the highest `(t, coder id, node id)` is cancelled. Because cycles
  in a functional graph are disjoint, one pass suffices.
- `resolve` is memoized per rebuild.
- `trash` groups deleted nodes by the `(stamp, coder)` of their winning `deleted`
  register; each group is one restorable deletion event, labeled by its topmost nodes.
- Merge links are decided before parent links, which then follow them (rules 3 and 6), so a node
  put into a merged group shows in what that group was merged into.
- `coder_state` splits a coder's work into what counts and what is left out (FORMATS §5.12), so
  everything that reads codings, comments or flags leaves it out without knowing. Units that do
  not count are passed in as `absent` and skipped.
- State flags produced here: `ParentCycle(node)`, `MergeCycle(node)`,
  `MissingParent(node)`, `UnknownCode(code)`, `DuplicateName(nodes)`,
  `ClockAhead(coder, by_ms)` (a stamp more than 5 minutes ahead of when the project was
  opened; produced by the session, which knows the time).
- Placeholders (rule 1) come from every coder's `codes` sets and from the *winning*
  consensus sets; a losing consensus register is invisible and creates nothing.
- Each node also records its raw winning `parent` and `merged_into` values, which
  the commands that move and merge need (§6).
- **Through one codebook.** `Effective::build(docs, codebook, absent)` reads that codebook's registers
  only (FORMATS §5.9). Codings made with another codebook go to each coder's `elsewhere`, not
  to their codes. `books(docs)` collects every codebook's metadata; a locked codebook ignores
  node and order registers stamped after the lock. The winning node registers with their
  stamps (`regs`) are kept, for copying and merging.
- `codebooks.rs` works on two such states: `translate` (a coding into another codebook),
  `compare` (what changed), and `parted` + `merge` (three-way merge without a stored base: a
  register stamped after the histories parted is a change, because copies keep stamps).

### 8.1 Taking in another copy (`incoming/`)

What is asked is SPEC §3.8, and what is written FORMATS §5.14.

```rust
impl Incoming {
    /// Compares a project `.zip` with the session's project, which stays as it is. `decisions` are
    /// those made earlier about the same file.
    pub fn open(session: &Session, zip: &[u8], decisions: Decisions) -> Result<Incoming, CoreError>;
    /// Who made the file and when, if it says so.
    pub fn origin(&self) -> Option<&Origin>;

    /// Every change that is new and makes a difference, and what becomes of it.
    pub fn changes(&self) -> impl Iterator<Item = &Change>;
    /// How many changes of my copy the other one does not know of.
    pub fn unseen(&self) -> usize;

    /// Decides the same about each of these, a change or several; `None` takes decisions back.
    pub fn decide(&mut self, which: impl IntoIterator<Item = Which>, choice: Option<Choice>);
    /// Says something about a unit, code or group: a comment of mine once it is merged.
    pub fn note(&mut self, on: CommentedOn, text: String) -> Result<(), CoreError>;
    pub fn decisions(&self) -> &Decisions;

    /// What the merge viewer shows (SPEC §3.9): the counts, a page of the changes, one in full.
    pub fn overview(&self, now_ms: u64) -> MergeOverview;
    pub fn list(&self, filter: &MergeFilter, page: usize) -> MergeList;
    pub fn detail(&self, about: &About) -> Option<MergeDetail>;

    /// My copy with everything from the other one and my decisions, and the units that somebody's
    /// codes came in on. Refused while a change that has to be decided is not.
    pub fn accept(&self, now_ms: u64, entropy: [u8; 16]) -> Result<Merged, CoreError>;
}
```

- **Prepared once** (`Basis`): the documents of both copies joined, each codebook as it reads in
  either, and where the copies differ at all. **Worked out anew after every decision** (`Outcome`):
  what becomes of each change, and what has to be written for that. So nothing in between can be
  out of date.
- `registers.rs` is the only place that says what a copy knows. `Two` is a shared register in both
  copies, typed by its value; `Relation` says who changed it.
- Settings and units go first, then codebooks, then consensus and people's work, because what
  becomes of the first can take away what the later ones are about. A change that then makes no
  difference is `moot` and not in `changes()`.
- Changes within one codebook depend on each other: moves and merges of both copies can close a
  circle, and a new node can be the same as one of mine. `nodes.rs` goes through all of them in
  rounds until everything fits, at most 50 times. After that it breaks what circles are left, which
  only contradictory decisions leave.
- A locked codebook reads differently from an unlocked one, so there is a `Reading` of each, as far
  as either can come out.
- **A decision** is kept with the latest stamp that my copy had. If I change the same thing later,
  before I merge, the decision does not count any more. Of two decisions about a change, the later
  one counts, be it about this one alone or about several. One about several is either about those
  that have to be decided or about all others, so no conflict is settled along with the rest. To
  take a new code in is to take it as it is proposed, which can be as the same as one of mine;
  `Separate` makes it one of its own.
- `unseen` is the same comparison seen from the other copy, with nothing decided.
- **What is shown** (`show/`) is asked for after each decision and holds nothing of its own. A
  thing with several changes, like a code with a new name and a new place, is one item. Codes and
  codings appear as they come out by what is decided so far, but stay where they are in the list
  whatever is decided. A property test checks that this is what a merge then does. A new code that
  is still to be decided appears as if it came in, and what is in a new group is only left out with
  it once the group is.
- `same.rs` compares the names of new codes with mine by the pairs of letters they have in common,
  and the units they are used on. It gives up beyond a million pairs of names. What it finds is only
  suggested.
- `accept` writes to my document only, everything with one stamp, and hands nothing out that could
  not be read again.

### 8.2 What to look at again (`recheck.rs`)

SPEC §4.12 says which units these are, and FORMATS §5.13 what a coder keeps for it: not their list,
but when they learned of what. `learned` compares two codebooks, or one before and after a merge.
`News` works out from what is kept, and from when each unit was coded or checked, what is news about
a unit.

- There is one register per code and kind of change. So units coded with one codebook, after one
  learned of a difference of another, are not listed for it when one goes back to that one.
- What one learned in one copy counts in all of their copies. If they learned it in two, the later
  time counts.
- If units are to re-check because of their values and the import that brought these is left out, the
  earlier values are news in turn. There may be nothing to say of what differs then.

## 9. Agreement statistics (`agreement.rs`)

### 9.1 Data

Inputs: a unit scope *U*, a set of coders *C* (|C| ≥ 2). The codes analyzed are the live
codes. With `codes(k, u)` as in FORMATS §5.5:

- coder *k* **has coded** unit *u* iff `codes(k, u)` says something, be it that nothing applies;
- for a code *c*, the value `x(k, u, c)` is **1** if `c ∈ codes(k, u)`, **0** if *k* has
  coded *u* and `c ∉ codes(k, u)`, and **missing** if *k* has not coded *u*.

So a unit a coder did not code is *missing* for that coder, and one where they said that nothing
applies is a row of zeros. Reported alongside every result: units in scope, units coded by exactly one
selected coder, units coded by none (both excluded from all statistics).

The four statistics are implemented generically for nominal data with *q* categories and
used here with *q* = 2; this lets the tests use published multi-category examples.

### 9.2 Percent agreement

For a pair of coders (*j*, *k*) let *U_jk* be the units both have coded. Per code:

```
PA = Σ_pairs |{u ∈ U_jk : x(j,u,c) = x(k,u,c)}|  /  Σ_pairs |U_jk|
```

Undefined when the denominator is 0. The denominator is reported as `pa_comparisons`.

### 9.3 Cohen's kappa

Per pair, over *U_jk*, with *N* = |U_jk| and the 2×2 table (a = both 1, b = j only,
c = k only, d = both 0):

```
po = (a + d) / N
pe = ((a + b)(a + c) + (c + d)(b + d)) / N²
κ  = (po − pe) / (1 − pe)
```

Undefined when *N* = 0 or `pe = 1` (neither coder varies). Per code, the reported value
is the mean over pairs where κ is defined, with the number of such pairs. The UI can
show the per-pair matrix.

### 9.4 Fleiss' kappa

Over *U_all*, the units coded by **all** coders in *C*; *n* = |C|, *N* = |U_all|,
`n_uj` = number of coders assigning category *j* to unit *u*:

```
p_j  = Σ_u n_uj / (N n)
P_u  = (Σ_j n_uj² − n) / (n (n − 1))
P̄    = Σ_u P_u / N
P̄e   = Σ_j p_j²
κ    = (P̄ − P̄e) / (1 − P̄e)
```

Undefined when *N* = 0 or `P̄e = 1`. *N* is reported as `fleiss_units`.

### 9.5 Krippendorff's alpha (nominal)

Over units with at least two non-missing values; *m_u* = number of values for unit *u*.
Coincidences, for categories *g*, *h*:

```
o_gh = Σ_u (number of ordered pairs of values (g, h) from different coders in u) / (m_u − 1)
n_g  = Σ_h o_gh        n = Σ_g n_g
Do   = Σ_{g≠h} o_gh / n
De   = Σ_{g≠h} n_g n_h / (n (n − 1))
α    = 1 − Do / De
```

Undefined when *n* ≤ 1 or `De = 0` (only one category observed). The number of
contributing units is reported as `alpha_units`.

### 9.6 Overall rows

For each statistic: mean, minimum and maximum over the codes for which it is defined,
with how many codes that is. Plus **exact-set agreement**: over all pairs and their
*U_jk*, the share of units where `codes(j, u) = codes(k, u)`.

Undefined values are reported as absent (`null`), never as 0 or 1, with the reason: *no
comparison* (no unit was judged by the coders needed) or *no variation* (every judgement
was the same, so `pe`, `P̄e` or `De` leaves nothing to divide by). The two are told apart
in integer arithmetic, not by comparing floating-point numbers.

Percent agreement is defined wherever two coders coded the same unit, so a code nobody
used has 100% (everyone judged it absent), while its κ and α are undefined. Such codes
raise the mean percent agreement; the overall rows say how many codes each figure covers.

**As built** (M7): one pass over the units in scope (`Tally`) counts, per code, only the
units where somebody used it; judgements of "absent" follow from the counts of coded
units that all codes share. The cost therefore grows with the codings, not with codes ×
units × pairs. The four statistics are functions of small count tables, in any number of
categories.

### 9.7 Reference values (test fixtures)

| Statistic | Source | Expected |
|---|---|---|
| Cohen's κ | 2×2 table a=20, b=5, c=10, d=15 | 0.400 |
| Fleiss' κ | Fleiss (1971), 30 patients × 6 raters × 5 diagnoses | 0.430 |
| Fleiss' κ | Wikipedia's worked example, 10 subjects × 14 raters × 5 categories (no source given there) | 0.210 |
| Krippendorff's α | Krippendorff (2011), binary example, 2 observers × 10 units | 0.095 |
| Krippendorff's α | Krippendorff (2011), 4 observers × 12 units with missing data, nominal | 0.743 |

The citations are in `tests/fixtures/agreement/README.md`. The same inputs, and a made-up
project with 4 coders, 60 units and missing codings, are also run through an independent
implementation, the R package `irr`; its answers are stored beside the fixtures
(`reference.csv`) and compared to 12 decimals. `just agreement-reference` regenerates
them with the `irr` pinned by `flake.nix`, in a development shell of its own. The README
there describes a bug in `irr`'s α that this comparison uncovered, and how it is avoided.

## 10. View engine (`view/`)

Turning a `View` into pages:

1. **Filter.** Keep units matching every filter (definitions in `SPEC.md` §6.2), and those
   the query says to `keep`. The `text` filter is literal and case-insensitive: both sides are lowercased with Rust's `str::to_lowercase`.
2. **Group.** The group key is the unit's values of the `group_by` fields, outermost first.
   Groups are ordered by natural sort of those values, field by field, empty ones last.
3. **Order within a group** (or over everything when ungrouped):
   - `source`: the unit's index in the dataset (FORMATS §5.11);
   - `sorted`: natural sort on each key field in turn (reversed when `descending`), then
     source index;
   - `shuffled`: ascending `fnv1a64(seed as 8 little-endian bytes ‖ unit id UTF-8)`,
     then unit id. The same seed gives everyone the same order, forever.
4. **Paginate.** Units flow through pages of `page_size` in that sequence (the UI asks for 1 in
   the layout `focus`). A page reports the group key of each unit so
   the UI can draw group headers.
5. **Neighbors.** `prev` and `next` of a unit are the adjacent units **within its
   group**, independent of page breaks; they are `null` at the edges of a group.

**Place** (`place.rs`). Going on by any grouping field works on the same sequence. The groups
one stays in come apart from the view's filters, because going on *at* that level has to see
past them. The previous and next group at a level carry over to the neighboring outer group.
The unit a step leads to is the first one in the same inner groups as the unit one comes from,
or else the first one of the group.

**Natural sort.** Split each string into maximal runs of ASCII digits and runs of
anything else. Compare run by run: two digit runs compare by numeric value (ignoring
leading zeros), two other runs by their lowercase forms, and a digit run sorts before a
non-digit run; a string whose runs are a prefix of the other's sorts first. Only if all
of that is equal, compare run by run again: digit runs by length ("7" before "07"),
other runs by their exact bytes ("A" before "a"). So "p3" sorts before "P10", and only
strings that are identical compare equal.

`fnv1a64` is implemented in the crate (offset basis `0xcbf29ce484222325`, prime
`0x100000001b3`); the standard library's hasher is not used because its output is not
guaranteed stable.

## 11. Importers (`import/`)

### 11.1 The plugin interface

```rust
pub trait Importer: Sync {
    fn id(&self) -> &'static str;                 // "long-table"
    fn label(&self) -> &'static str;              // "Long table"
    fn description(&self) -> &'static str;        // one sentence shown in the picker
    fn accepts(&self) -> &'static [&'static str]; // extensions, e.g. ["csv", "tsv", "xlsx"]

    /// The options form for these files, given what has been chosen so far.
    /// Called again after every change, so earlier answers can shape later questions
    /// (choosing a sheet determines the column choices). Must answer even when the
    /// answers so far are incomplete or do not fit together.
    fn options(&self, files: &[SourceFile], chosen: &Options) -> Result<Vec<OptionSpec>, CoreError>;

    /// Produce the dataset. Must validate `chosen` itself (with `options::resolve`).
    fn import(&self, files: &[SourceFile], chosen: &Options) -> Result<Imported, CoreError>;
}

pub struct SourceFile<'a> { pub name: &'a str, pub bytes: &'a [u8], pub modified: u64 }
pub struct Imported { pub dataset: Dataset, pub options: Options /* resolved, recorded */,
                      pub numbered: bool /* units are only called by their rows */,
                      pub skipped: Vec<Skipped /* reason, count */>, pub warnings: Vec<String> }

// options.rs
pub struct OptionSpec { pub key: String, pub label: String, pub help: String,
                        pub required: bool, pub kind: OptionKind }   // kind is flattened in JSON
pub enum OptionKind {                                                 // JSON tag "kind"
    Choice      { choices: Vec<Choice>, default: Option<String> },
    MultiChoice { choices: Vec<Choice>, default: Vec<String> },
    Text        { default: String },
    Integer     { min: i64, max: i64, default: Option<i64> },
    Flag        { default: bool },
}
pub struct Choice { pub value: String, pub label: String }
pub type Options = BTreeMap<String, OptionValue>;   // Text | List | Integer | Flag (untagged)
pub fn resolve(specs: &[OptionSpec], chosen: &Options) -> Result<Resolved, CoreError>;
/// Those of the answers given for another file that can be given here too.
pub fn fitting(specs: &[OptionSpec], answers: &Options) -> Options;
```

Importers return `CoreError` like the rest of the core (code `import_failed`,
`invalid_request` for answers that do not fit, `limit_exceeded`); there is no separate
import error type. Importers read exactly one file each.

`OptionSpec` is also the shape renderers use to declare their options, so the UI has one
generic options form.

`ImportJob` holds the source files (refusing any over 50 MB unread) and answers
`options`, `preview` (the first 20 units, the total, skipped counts, warnings) and
`create_project` (the bytes of `project.json` and of the first batch, with ids from the
caller's entropy). Each call re-reads the file; caching parsed tables is left
until the new-project screen shows it is needed.

The registry is a function returning `&'static [&'static dyn Importer]`. There is no
dynamic loading.

### 11.2 Shared tabular reader

`tabular::read(file) -> Result<Tables, CoreError>`, where `Tables` holds a kind
(delimited or workbook) and `RawTable { name, label, rows: Vec<Vec<String>>, warnings }`
with `rows[i]` being spreadsheet row `i + 1` (rows have different lengths; missing cells
are empty):

- `.csv` (comma) and `.tsv` (tab) via the `csv` crate: one table named after the file;
  a leading UTF-8 BOM is stripped; input that is not valid UTF-8 is an error naming the
  line and telling the user to re-save as UTF-8. The `csv` crate skips blank lines, so
  the reader counts the line breaks between records to keep row numbers equal to a
  spreadsheet's.
- `.xlsx` via `calamine`'s streaming cell reader (`worksheet_cells_reader`), not its
  dense `Range`: a sheet with cells in A1 and XFD1048576 would otherwise allocate the
  whole bounding box. One table per sheet; every cell becomes a string (numbers in
  their shortest exact form, dates as ISO 8601, booleans as `true`/`false`, formulas as
  their cached value, errors as empty with a warning). Exact rules: SPEC §2.2.
- Rows, columns and cells are capped as they are read (FORMATS §1.6), so a hostile
  file is refused before it can exhaust memory; the per-project value cap (units ×
  fields) is checked as units are built.

### 11.3 Common behavior of table importers

- The header row gives field names. An empty header becomes `column_<n>`. A repeated
  header gets a numeric suffix and a warning.
- Rows whose cells are all empty are skipped and counted.
- Unit ids: the chosen id columns joined with `|`; if none are chosen, `r<row number>`
  using the spreadsheet row number. Duplicate ids are an **error** listing the first few.
- Limits (FORMATS §1.6) are enforced before and after parsing.

The three v1 importers, their options and exact unit construction are specified in
`SPEC.md` §2.

### 11.4 Adding an importer

1. Add `import/<name>.rs` implementing `Importer`.
2. Add it to the registry in `import/mod.rs`.
3. Add cases under `crates/core/tests/fixtures/import/` (one directory per case; the
   format is described at the top of `crates/core/tests/suite/import.rs`), generate their
   expected files with `BLESS=1 cargo test --test suite import::`, and review every one.
4. Document it in `SPEC.md` §2.

Nothing in the web app changes: the importer picker, options form and preview are
generic.

### 11.5 Adding units to a project (`adding.rs`)

SPEC §2.7 says what becomes of each unit of the file. `ImportJob` has three functions for it:

- `options_like(importer, answers)` gives the answers to start the form with: those of an earlier
  import, without the ones that the form for this file does not accept. A list that has all of them
  by default, like the sheets of a workbook, starts with all of this file's.
- `compare(session, importer, chosen)` gives an `Addition`: how many units are what to the project
  (`Known`), the first of each kind, and which fields only one side has.
- `add_to(session, importer, chosen, how, now, entropy)` gives every file of the project with one
  batch more. Like `Incoming::accept`, it leaves the session alone and reads what it made before
  handing it out: the web app stores the files and opens the project again.

Units are found **by id** first. A unit whose id the project does not have is looked for **by its
values**, without the empty ones and whatever order the fields are in, among the units that the file
does not name; also among those left out. Each of those is found once, so three equal rows beside
two equal units are two repeated ones and a new one.

Units that are only called by their rows (`Imported.numbered`) get a hash of all the importer made
of the file before their ids (`told_apart`; FORMATS §3), so that row 5 of this file is never taken
for row 5 of another one.

The new batch is stamped above everything seen, so its versions of units count by themselves
(FORMATS §5.11). Only where somebody has decided for one version of a unit does `add_to` write that
this one counts, into the document of whoever adds it.

## 12. Summaries (`summary.rs`)

Input: scope, a source layer (one coder, or consensus), optionally a field.

For every live node in displayed order: `total` = number of units in scope whose set (in
the source layer) contains the code; for a group, units whose set contains **any** code
beneath it (a unit counts once). If a field is given, the same count per distinct value
of that field (values in natural order; more than 50 distinct values is an error asking
for a different field; the values are those of all units in scope, coded or not). The
roll-up (`Effective::carried`) is the one the codebook panel's counts use. The last row, without
an id, counts the units on which nothing applies the same way. Also returned: the number of units
in scope the source has coded, to serve as the denominator for percentages.

## 13. Exports and bundles (`export/`)

Formats are FORMATS §7–§9. Notes:

- CSV writing uses the `csv` crate. XLSX writing uses `rust_xlsxwriter`'s
  `save_to_buffer`, writing every cell with the string or number API (never the formula
  API).
- The workbook's creation time is set explicitly with
  `DocProperties::set_creation_datetime` from the export request (never left to the
  library), so that the same request always yields the same bytes (golden files).
- `bundle::pack` writes `project.json`, every data file, one canonical, joined coder file per
  coder, and `export.json`: who made it, and when. The request has the time and the day, since the
  core has no clock. `bundle::unpack` returns the project and that note (`Bundle { project, origin }`).
  It enforces the path whitelist and size limits **before** inflating each entry (declared sizes are
  checked, and inflation stops at the limit regardless of what the header claims).

As built (M8):

- One entry point, `session.export(ExportRequest)`, gives every file including the bundle:
  `{ name, mime, bytes }`. `agreement.csv` and `summary.csv` are made from the answer to
  the same query the screen runs. Numbers are written in full (the shortest decimal that
  reads back as the same value); the screen rounds them.
- Every cell of the workbook is a string: neither sheet has a numeric column.
- The bundle's entries carry the fixed date 1980-01-01, so equal requests for equal projects give
  equal bytes. `pack` refuses what `unpack` would refuse. `unpack` takes the raw entry names,
  which no other encoding or extra field can rename, and returns `project.json` first, then the
  data files, oldest first, and the coder files by id.
- Codebook files are parsed into a flat, depth-first list (`FileNode { depth, … }`). The
  only recursion is in `serde_json`, which limits its own depth; the format's limit of 50
  groups is below that.
- Everything is built in memory. At the design size a release WASM build takes 10 ms for
  `codes.csv`, 124 ms for the workbook and 29 ms for the bundle.

## 14. Diff (`diff.rs`)

`diff::lines(old, new)` returns a list of `{ tag: equal | delete | insert, old_line?,
new_line?, text }` computed with the `similar` crate (Myers, line granularity). Line
endings are normalized to `\n` for comparison only. Inputs above 2 MB each are refused.

As built (M5):

- A line ends at `\n` or `\r\n` and the ending is not part of it; a lone `\r` is
  content. There is no empty line after a final newline, so texts that differ only in
  line endings or a final newline compare equal. An empty text has no lines.
- Line numbers are 1-based; `old_line` is set on `equal` and `delete` lines, `new_line`
  on `equal` and `insert` lines. Within a changed block, deletions come before
  insertions.
- Inputs with more than 50 000 lines are refused too (`limit_exceeded`, with `side` and
  `lines` in `detail`). Myers takes time proportional to the input size times the number
  of differences; its slowest case is a long text made of a few repeated lines (blank
  lines, braces), measured at 3 s natively for 400 000 such lines. The core reads no
  clock, so it cannot use `similar`'s deadline; the line limit bounds that case at about
  0.2 s natively instead, far above any real snapshot (SECURITY.md T14).
- Tests: unit tests for each rule above, and a property test that the kept and deleted
  lines rebuild the old text, the kept and inserted lines the new one, numbered
  consecutively.

`diff::words(old, new)` compares in the same way word by word, for the merge viewer. It returns
both texts in pieces, `{ text, differs }`, so that they can be shown beside each other with the
differences marked. A word is a run of letters and digits, any other sign is one by itself, and the
space after either belongs to it but is not compared. The limits are those of the lines.

## 15. Errors and panics

- `CoreError { code, message, detail }`. `code` is a stable identifier the UI can
  switch on: `invalid_request`, `invalid_file`, `newer_version`, `limit_exceeded`,
  `wrong_project`, `import_failed`, `unknown_unit`, `not_live`, `would_cycle`, `locked`; `message` is a
  human-readable sentence; `detail` is a string map of structured context (`file`,
  `row`, `option`, `node`).
- An error about a file names it, in the message and as `file` in `detail`.
- A panic means a bug in the core. `crates/wasm` installs a panic hook that logs the
  message with `console.error`; the trap surfaces in JavaScript as a `RuntimeError`.
  The embedder must then stop using the instance and must not write anything derived
  from it (see `web/ARCHITECTURE.md` §5.4).

## 16. Dependencies

| Crate | Used for | Why not avoid it |
|---|---|---|
| `serde`, `serde_json` | all JSON | de-facto standard; strict parsing with `deny_unknown_fields` |
| `csv` | CSV/TSV read and write | correct quoting and edge cases are easy to get wrong by hand |
| `calamine` | XLSX read | parsing untrusted workbooks belongs in a maintained, pure-Rust parser |
| `rust_xlsxwriter` | XLSX write; the XLSX test fixtures, from readable descriptions | the two-sheet workbook export was requested |
| `zip` | bundles | already present transitively through the two crates above |
| `similar` | line diff | small, well-tested |
| `wasm-bindgen` | `crates/wasm` only | the boundary |
| `ts-rs` (optional feature `typegen`) | TypeScript type generation | keeps UI and core types from drifting |
| `proptest` (dev) | property tests | shrinking makes merge bugs diagnosable |

No error-handling, logging, random-number, time or CRDT crates. The canonical writer for
coder files is hand-written (about a page of code) because `serde_json`'s pretty printer
cannot produce the one-entry-per-line layout.

**Spike S1 (M0): `calamine` and `rust_xlsxwriter` on `wasm32-unknown-unknown`.** Both
build and run (calamine 0.39 reading from a `Cursor`, rust_xlsxwriter 0.105
`save_to_buffer`; checked by writing a workbook and reading it back under Node). Findings
that bind the implementation:

- `Workbook::new()` reads the system clock to initialize the document properties. On
  `wasm32-unknown-unknown` that **panics** ("time not implemented on this platform")
  unless rust_xlsxwriter's `wasm` feature is enabled, which makes it call JavaScript's
  `Date.now()` instead. The core enables that
  feature for the wasm32 target only (`[target.'cfg(target_arch = "wasm32")'.dependencies]`),
  which adds `js-sys` to the core's wasm32 build, and overrides the value read (§13), so
  the clock never affects output. Repeated exports were confirmed byte-identical.
- Strings beginning with `=` written with `write_string` read back as strings, not
  formulas (SECURITY.md T11).
- Size: the two crates and `zip` add about 1.2 MB to the WASM module (about 450 KB
  gzipped). With the exports (M8) the whole release module is 2.9 MB, 0.86 MB gzipped
  (1.9 MB before).
- `zip` (pulled in by both) depends on `getrandom`, which it calls only to encrypt
  archives and to name temporary extraction directories, neither of which the core
  uses. The core still has no randomness of its own.

## 17. Testing

Everything here runs with `cargo test` on the native target; no browser is needed.

- **Unit tests** beside each module: id patterns, strict parsing (every validation rule
  in FORMATS §4.4 has an accepting and a rejecting case), canonical writer round trips
  byte for byte, natural sort, shuffle stability, each command's preconditions and
  effects, each filter.
- **Property tests** (`proptest`):
  - `join` is commutative, associative and idempotent;
  - the effective state is unchanged by permuting documents, duplicating documents, or
    replacing two documents of one coder by their join;
  - the effective state never panics on any schema-valid input; its tree is a forest;
    every live node appears exactly once; `resolve` is idempotent and never returns a
    deleted or merged-away code;
  - opening a project never panics, whatever the bytes of its files;
  - every proper prefix of a canonical file is rejected (truncation is always detected),
    except the one lacking only the final newline, which holds the complete document;
  - after any accepted command, every register it wrote has a stamp above everything
    seen, and no command closes a parent or merge cycle with a link it writes;
  - after `MoveNode`, the node is displayed exactly where requested and no other node
    moves except those beneath it; after `UnmergeNode`, only codes whose merge chain ran
    through the unmerged code change what they count as, and only what was in a merged group goes
    back to it; after `MergeNode`, only what was in the merged group shows elsewhere.
  - for any state, the exported codebook imported into an empty project exports to the same
    bytes, and the unpacked bundle has the same effective state;
  - `bundle::unpack` refuses arbitrary and mutated archives without panicking;
  - any two copies of a project can be merged whatever is decided; the same file then has nothing
    new, and whoever made it can take in what comes out and gets the same; no decisions, however
    damaged, make it panic.
- **Simulation** (`tests/suite/simulation.rs`): three people, one of them on two computers, work, add
  units and merge each other's files by chance, deciding by chance. A file that was merged has
  nothing new; whoever leaves everything out sees what they saw before; whatever there is to decide
  makes a difference; a copy that has all of mine comes in as it is; and once one of them has
  everybody's files and the others have that one's, all copies are the same. A failure tells what
  everybody did.
- **Adding units** (`tests/adding.rs`): every row of the table in SPEC §2.7, columns that only one
  side has, files without ids, two people who add the same file, and limits.
- **Merging, case by case** (`tests/suite/incoming.rs`): every row of the table in SPEC §3.8, taken in and
  left out, and every way to settle a conflict, with the people and copies of
  `tests/suite/common/pair.rs`. A unit test takes each register out of the example of FORMATS §4.1 in
  turn, and checks that it is then new in the other copy, or silent for a stated reason.
  `tests/review.rs` checks what is shown before that.
- **Worked cases**: every row of FORMATS §5.8 (`tests/suite/worked_cases.rs`), with sessions that pass
  their work around through a `Pool` (`tests/suite/common/mod.rs`).
- **Codebooks** (`tests/codebooks.rs`): copying, switching and the codings that wait for
  review, locking (including edits stamped after a lock), comparing, merging with and without
  conflicts, the codes column in its own codebook.
- **Golden files**: importer fixtures → expected data files; every export → expected
  bytes (for the workbook, the cells read back; `tests/suite/export.rs`); agreement fixtures
  (§9.7).
- **Frozen projects** (`tests/suite/compat.rs`): a project of every version that changed the formats, as
  that version wrote it, still opens and says the same (`/docs/VERSIONING.md`). The one of the
  current version uses every member of every file.
- **Type generation check**: `just gen` leaves the working tree unchanged.

Property tests run 256 cases in `just test` and 10 000 in `just test-deep`, which `just ci`
includes.

## 18. Performance budget

Design target: 5 000 units, 5 coders, a few hundred nodes. Budgets, measured in a
release WASM build under Node by `just bench` (`crates/bench`):

| Operation | Budget |
|---|---|
| Rebuild effective state | < 20 ms |
| `Page` query | < 5 ms |
| `own_file` | < 30 ms |
| `Agreement` over all units | < 100 ms |
| `Incoming`: one more decision, then the counts, a list and that change in full | < 100 ms |

If the rebuild misses its budget, the first response is to move the WASM instance into a
Web Worker (the API is already message-shaped), not to make the merge incremental.

**Measured in M2** (2026-12-04; 5 000 units, 5 coders each coding about 90% of them,
300 nodes, 10 views; coder files of about 390 KB; a desktop x86-64 machine):

| Operation | Median | Budget |
|---|---|---|
| A command, including the full rebuild of the effective state | 11.9 ms | 20 ms |
| `own_file_bytes` | 2.7 ms | 30 ms |
| `put_file` of another coder's file (parse and rebuild) | 18.4 ms | — |

Both budgeted operations are within budget, so the core stays on the main thread. The
margin for the rebuild is less than 2×: on a slow laptop it may approach the budget,
which is why `just bench` exists to re-measure. `Page` and `Agreement` are measured when
they exist (M4, M7). **Measured in M6** (same setup): `Compare` listing the
disagreements among all units, median 3.8 ms; it has no budget of its own. **Measured in
M7**: `Agreement` over all units and all five coders, 16 ms against its budget of 100 ms;
`Summary` with a breakdown by field, 4.1 ms. **Measured in M10**:
the `Codebook` query, which reruns after every change, went from 19 ms to 4 ms by looking up
the groups above a code once per code instead of once per coding (`Effective::tally`); a
property test holds its counts equal to those of `Summary`. **Measured for 3.0**: a file with all
that four other coders did, 19 899 changes, takes 105 ms to open for merging, 68 ms for each
decision with everything the merge viewer then shows, and 84 ms to merge. `just bench` is not part of
`just ci`, because timing on shared CI machines is too noisy for a pass/fail gate.
