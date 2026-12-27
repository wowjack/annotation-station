# On-disk formats

This document is normative and serves as the ground truth.

A project is a folder. Everything Annotation Station knows about a study is in that folder
as plain, human-readable JSON. There is no database, no server, and no browser-side state
that matters for correctness.

```
my-study/
├─ project.json            written once, when the project is created
├─ data/
│  └─ units.json           written once, when the project is created
└─ coders/
   ├─ alex-7f3a.json       written only by Alex's app
   └─ bo-91be.json         written only by Bo's app
```

Two rules shape everything below:

1. **One writer per file.** After creation, the only file an app instance ever writes is
   the coder file of the person using it. Sync clients and hand-copying therefore never
   have to resolve a conflict between two people.
2. **State is a function of the files.** The effective project state (codebook, setup,
   consensus, everyone's codings) is computed from the set of valid coder files currently
   in `coders/`. There is no operation log and no history to replay.

---

## 1. Conventions

### 1.1 Encoding

JSON, UTF-8 without BOM, `\n` line endings, exactly one trailing newline.

### 1.2 Format tag and version

Every file begins with two members:

```json
"format": "annotation-station/<kind>", "version": "2.0"
```

`version` is the **format version**, `"major.minor"`: the app release that last changed any of
the formats (`VERSIONING.md`). All kinds of file share it; the current one is `"2.0"`. Files written
before 2.0 have a number instead, counted per kind of file: 1–4 for `project.json`, 1–5 for coder
files, 1 for the others. They are **version 1.x**, older than every `"major.minor"`.

A reader checks these **before anything else**:

- unknown `format` → reject: "not an Annotation Station file";
- `version` newer than the reader's format version → reject: "saved by Annotation Station
  *x.y*, which is newer than this one; reload the page";
- a `version` that is neither `"major.minor"` (digits, no leading zeros, major at least 2) nor a
  number some 1.x app wrote for that kind of file → reject;
- otherwise parse strictly. **Unknown members are errors**, never silently ignored.

Every change to a format, including a purely additive one, gives a new format version. A reader
reads every version up to its own: a file of an older version is **converted** to the current one
first, one step per version (`crates/core/ARCHITECTURE.md` §4.1). Each step says what it cannot
carry over; the app tells the user (`SPEC.md` §3.8). Within one major version a step may not drop
anything. Older versions of each kind are described under that kind.

### 1.3 Identifiers

| Kind | Form | Example | Notes |
|---|---|---|---|
| project | `p_` + 10 chars | `p_4f8k2m9x1q` | |
| group | `g_` + 10 chars | `g_2b7d9k3mzz` | The prefix *is* the kind |
| code | `c_` + 10 chars | `c_5k2m9x1qab` | The prefix *is* the kind |
| codebook | `b_` + 10 chars | `b_7q2w4e6r8t` | The project's first codebook is always `b_0000000000` |
| comment | `m_` + 10 chars | `m_5k2m9x1qab` | Unique among the comments on a unit |
| span (reserved) | `s_` + 10 chars | | Not used yet |
| coder | slug + `-` + 4 hex digits | `alex-7f3a` | slug: `[a-z0-9]+(-[a-z0-9]+)*`, ≤ 24 chars |
| unit | opaque string | `R_1a2b\|Q1` | 1–500 bytes, no control characters; produced by the importer |

The 10 characters are lowercase Crockford base32 (`0123456789abcdefghjkmnpqrstvwxyz`),
generated from caller-supplied entropy.

Because a node's kind is its id prefix, a code can never become a group or the reverse,
and two coders can never disagree about what kind a node is.

`consensus` is a reserved word in exports; it can never collide with a coder id because
coder ids always end in `-` + 4 hex digits.

### 1.4 Registers and stamps

Every mutable value is a **register**:

```json
{"t": 1796400845123, "v": <value>}
```

- `v` is the value.
- `t` is the **stamp**: an integer from 1 to 8 640 000 000 000 000.

Stamps are assigned by the app, one per command (one user action):

```
t = max( now_ms,
         highest stamp in any coder file loaded so far + 1,
         highest stamp this session has issued + 1 )
```

All registers written by one command carry the same stamp. Consequences:

- an edit made after *seeing* another edit always has a higher stamp, regardless of how
  wrong either machine's clock is;
- edits made without seeing each other are ordered by wall clock when clocks are sane,
  and arbitrarily but deterministically otherwise.

The author of a register is not stored in it: it is the `coder` of the file it is in.

### 1.5 Canonical form

Coder files are always written in canonical form, so that the same state always yields
the same bytes (which makes "does my file need saving?" a byte comparison and keeps
diffs and sync traffic small):

- top-level members in the order shown in §4.1, one per line, not indented;
- every map sorted by key (byte order);
- one entry of `units`, `nodes` and `consensus` per line, not indented; an
  empty map is written `{}` on the member's line; an absent register (such as `uses`,
  `root_children` or `setup`) is left out;
- each entry of `codebooks` starts on its own line with its id and `{`, then has its members
  one per line in the order `name`, `from`, `locked`, `root_children`, `nodes`, `consensus`,
  and ends with `}` on a line of its own;
- inside a register, `t` then `v`; other object members in byte order of their names;
- sets (`codes`, consensus values) sorted ascending; ordered lists (`children`,
  `root_children`) kept in their order;
- one space after the colon of each top-level member and of each map entry, exactly as
  in §4.1; no other insignificant whitespace;
- strings escaped as JSON requires and nothing more (non-ASCII characters are written
  as themselves).

"Canonical bytes of a value" below means that value serialized this way.

### 1.6 Limits

Exceeding a limit is an error that names the limit; nothing is truncated silently.

| Limit | Value |
|---|---|
| Source file accepted by an importer | 50 MB (50 × 2^20 bytes) |
| Table in a source file | 1 048 576 rows, 16 384 columns (a spreadsheet's limits) |
| Cells read from a source file | 10 000 000, counting empty cells left of filled ones |
| Units in a project | 20 000 (design target: 5 000) |
| Values in a project (units × fields) | 10 000 000 |
| Project name | 1–200 characters, no control characters |
| Coder file size | 20 MB |
| Codebook file size | 5 MB |
| Depth of a node in a codebook file | 50 groups above it |
| Coder files in a bundle | 100 |
| All files of a bundle together, uncompressed | 500 MB |
| Nodes in a codebook | 10 000 |
| Node name | 1–200 characters |
| Description | 10 000 characters |
| Comment | 1–10 000 characters, not only spaces |
| Coder display name | 1–80 characters |

---

## 2. `project.json`

Written once at project creation; the app never modifies it.

```json
{
  "format": "annotation-station/project",
  "version": "2.0",
  "project": "p_4f8k2m9x1q",
  "name": "Intro CS reflections, Fall 2026",
  "created": 1796400000000,
  "app": "2.0.0",
  "import": {
    "importer": "wide-table",
    "options": {
      "first_data_row": 2,
      "header_row": 1,
      "id_columns": ["ResponseId"],
      "question_columns": ["Q1", "Q2"],
      "sheet": "Sheet1",
      "skip_empty": true
    },
    "sources": [{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}],
    "units": 412
  },
  "setup": {
    "group_by": ["question"],
    "order": {"kind": "sorted", "keys": [{"field": "ResponseId", "descending": false}]},
    "show": [
      {"field": "condition", "renderer": "text", "options": {}, "table": true},
      {"field": "response", "renderer": "text", "options": {}, "table": true}
    ],
    "codes": {"field": "themes", "separator": ",", "label": "Suggested", "names": {}},
    "layout": "focus",
    "page_size": 50,
    "filters": [{"kind": "disagreement"}]
  }
}
```

| Member | Meaning |
|---|---|
| `project` | Project id. Every other file in the folder must carry the same id. |
| `name` | Display name. |
| `created` | Creation time, ms since the Unix epoch. |
| `app` | App version that created the project. |
| `import` | The **import recipe**: which importer, with which options, read which source files, producing how many units. It is provenance; the app never re-runs it. |
| `import.options` | Every option that has a value, **defaults included** (so the recipe is complete without knowing a given app version's defaults); optional options left unanswered are absent. Text answers are stored without surrounding whitespace. |
| `import.sources` | One entry per source file (exactly one so far): file name, size in bytes, last modification time in ms since the Unix epoch. All three are required. |
| `setup` | What the columns of the data are for (`SPEC.md` §6.1). Always written; see below for a file without it. `codes` is an object or `null`; its `names` maps a name in the data to the code id it means. In a coder file's `setup`, `codes` can also have `codebook`, the codebook whose names the field uses (§5.6); the app never writes it into `project.json`, which is made when the project has one codebook. `filters`, the filters everybody starts with (`SPEC.md` §6.2), is left out when there are none. |

A project whose setup names fields that `data/units.json` does not have is refused.

The setup belongs to nobody. A coder who changes it writes a `setup` register into their own
file, and that counts over the one here (§5.6), whenever it was made. With the app closed on
every machine, it may be edited by hand.

`setup` may be left out, as in version 1; the default setup then applies (`SPEC.md` §6.6). The app
always writes one.

**Earlier versions** are converted when read (§1.2) and never rewritten:

- **Version 1** has neither `setup` nor `views`.
- **Version 2** has `views`, a list of `{ id, view }`. The first one gives the setup: its
  grouping, order, fields, layout and page size. Fields are shown in tables if the first view
  with the layout `table` had them, or all if there was none. Its filters and the other views
  are not kept, and the conversion says so. An empty list is as version 1.
- **Version 3** is version 4 whose setup has no `filters`.
- **Version 4** is `"2.0"`.

Layout, as written by the app: two-space indentation; objects one member per line;
lists, the entries of `sources`, and the parts of the setup on one line with `", "` and
`": "` separators, except that its `show` has one entry per line, and its `filters` (last, if
any) are on one line; `options` of the
import in byte order of their keys. Readers accept any JSON layout; the header check of
§1.2 also requires the file to be a JSON object.

---

## 3. `data/units.json`

Written once at project creation; never modified.

```json
{
  "format": "annotation-station/units",
  "version": "2.0",
  "project": "p_4f8k2m9x1q",
  "fields": ["ResponseId", "condition", "question", "response"],
  "units": [
    {"id": "R_1a2b|Q1", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q1", "response": "I was confused by the loop."}},
    {"id": "R_1a2b|Q2", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q2", "response": "More worked examples."}}
  ]
}
```

- `fields`: every field name, in display order; at least one, each non-empty, no
  repeats. Every unit has exactly these fields.
- `units`: one per line, in **source order** (the order the importer produced them).
  Source order is itself one of the orders of a setup. Each unit's values are written in the
  order of `fields`, with `", "` and `": "` separators, exactly as in the example; readers
  accept them in any order but reject a missing, extra or repeated one.
- All field values are strings. They are stored exactly as imported and are **never
  transformed afterwards** (this is what will keep character offsets valid when span
  coding is added).
- Unit ids are unique within the file.

In 1.x this file was marked version 1; nothing else about it has changed.

---

## 4. `coders/<coder-id>.json`

### 4.1 Example

```json
{
"format": "annotation-station/coder",
"version": "2.0",
"project": "p_4f8k2m9x1q",
"coder": "alex-7f3a",
"name": {"t":1796400000000,"v":"Alex"},
"uses": {"t":1796401000000,"v":"b_7q2w4e6r8t"},
"units": {
"R_1a2b|Q1": {"codebook":{"t":1796400845123,"v":"b_0000000000"},"codes":{"t":1796400845123,"v":["c_5k2m9x1qab","c_8h3n4p7rcd"]},"comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}},
"R_1a2b|Q2": {"codebook":{"t":1796401100000,"v":"b_7q2w4e6r8t"},"codes":{"t":1796401100000,"v":[]},"comments":{"m_5k2m9x1qab":{"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}},"discuss":{"t":1796400900001,"v":true}}
},
"setup": {"t":1796400300000,"v":{"codes":{"field":"response","label":"Suggested","names":{"Delight":"c_5k2m9x1qab"},"separator":","},"filters":[{"kind":"disagreement"}],"group_by":["question"],"layout":"focus","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50,"show":[{"field":"response","options":{},"renderer":"text","table":true}]}},
"codebooks": {
"b_0000000000": {
"locked": {"t":1796400990000,"v":true},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"name":{"t":1796400100000,"v":"Joy"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {
"R_1a2b|Q1": {"t":1796400999000,"v":["c_8h3n4p7rcd"]}
}
},
"b_7q2w4e6r8t": {
"name": {"t":1796401000000,"v":"Version 2"},
"from": {"t":1796401000000,"v":["b_0000000000"]},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"name":{"t":1796401050000,"v":"Delight"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {}
}
}
}
```

### 4.2 Members

| Member | Type | Meaning |
|---|---|---|
| `project` | project id | Must equal `project.json`'s. |
| `coder` | coder id | Whose document this is. **Identity comes from this member, not from the file name.** |
| `name` | register of string | Display name. |
| `units` | map unit id → unit registers | This coder's **personal** layer. |
| `uses` | register of codebook id | The codebook this coder codes with. Optional; the first codebook if absent. |
| `units[u].codebook` | register of codebook id | The codebook `codes` was written with. Written with the same stamp as `codes`; the first codebook if absent. |
| `units[u].codes` | register of set of code ids | The whole set of codes this coder applies to unit `u`. `[]` means "none". |
| `units[u].comments` | map comment id → register of a comment | This coder's comments on unit `u` (below). |
| `units[u].discuss` | register of boolean | The flag ("Flag" in the app; the name is from before it was called so). |
| `setup` | register of a setup | **Shared.** What the columns are for, if this coder changed it (`SPEC.md` §6.1). Optional. |
| `codebooks` | map codebook id → codebook registers (§4.6) | **Shared.** Edits this coder made to each codebook. |

All members from `name` down are optional except `name`; absent maps are equivalent to
empty maps.

A **comment** is an object, kept in its author's file only, so only they can change it:

| Member | Type | Meaning |
|---|---|---|
| `text` | string | What it says; `""` once deleted. |
| `reply_to` | comment id | Optional. The comment it answers, which may be another coder's. Replies are one level deep: the app answers the first comment of a thread, even when replying to a reply. |
| `posted` | stamp | When it was first posted. Kept when it is edited, so the register's `t` later than `posted` means "edited". |
| `deleted` | boolean | Optional, `false` if absent. A deleted comment is kept so its replies keep their thread. |

In §4.1, Alex's comment on `R_1a2b|Q1` answers comment `m_2b7d9k3mzz`, from another coder's
file; it was posted at `1796400950000` and edited at `1796400960000`.


### 4.3 Node registers

| Register | On | Value | Default if nobody wrote it |
|---|---|---|---|
| `name` | groups, codes | string | `"(unnamed)"` |
| `description` | groups, codes | string | `""` |
| `color` | groups, codes | `"#rrggbb"` (lowercase hex) or `null` = inherit from parent | `null` |
| `parent` | groups, codes | group id, or `null` = top level | `null` |
| `deleted` | groups, codes | boolean | `false` |
| `merged_into` | codes only | code id, or `null` | `null` |
| `children` | groups only | ordered list of node ids | `[]` |

### 4.4 Validation

A coder file is accepted only if **all** of the following hold; otherwise the whole file
is rejected and reported (it is never partially used):

- size within the limit; valid UTF-8; valid JSON; `format` and `version` as in §1.2;
- no unknown members anywhere;
- `project` equals the project's id;
- every id matches its pattern (§1.3); every key of `codebooks` starts with `b_`, every key of
  `nodes` with `g_` or `c_`;
- `from` has no duplicates and does not name its own codebook; a codebook has at most the
  limit's number of nodes;
- every unit id used as a key exists in `data/units.json`;
- every stamp is an integer in range;
- `codes` and consensus values contain only `c_` ids, without duplicates;
- `parent` is `null` or a `g_` id; `merged_into` appears only on `c_` nodes and is `null`
  or a `c_` id; `children` appears only on `g_` nodes and has no duplicates;
- `color` is `null` or matches `^#[0-9a-f]{6}$`;
- strings respect the limits in §1.6; names (of coders and nodes) contain no control
  characters; comments and descriptions may contain line breaks and tabs but no other
  control characters;
- a comment's `posted` is a stamp no later than its register's `t`; it does not answer itself;
  a deleted comment has text `""`, any other has 1–10 000 characters, not only spaces;
- `root_children` has no duplicates;
- the setup is valid and names only fields that exist in `data/units.json`.

Referencing a node id that no file defines is **not** a validation error (the defining
file may simply not have arrived yet); §5.4 says how such references are shown.

### 4.5 What a coder file contains

A coder file holds **this coder's latest write to each register they have ever written,
and nothing else**. It does not contain other people's edits, and superseded entries are
never pruned. In particular:

- a code's definition lives only in the files of the coders who created or edited it;
- **deleting a coder file removes that coder's contributions**, including the names of
  codes only they ever touched (§5.4 rule 1 shows what readers then display).

### 4.6 Codebook registers

| Member | Type | Meaning |
|---|---|---|
| `name` | register of string | The codebook's name, 1–200 characters. The first codebook is called "Codebook" until someone names it. |
| `from` | register of list of codebook ids | What it was made from: one id for a copy, two for a merge, none for an empty one. Written once, when it is made. Its stamp is when it was made. |
| `locked` | register of boolean | Whether it is locked (`SPEC.md` §5.7). |
| `root_children` | register of list of node ids | Order of the top-level nodes. |
| `nodes` | map node id → node registers (§4.3) | Edits of this codebook's codes and groups. |
| `consensus` | map unit id → register of set of code ids | The team-agreed set for a unit, in this codebook; `[]` means cleared. |

All members are optional. A copy writes the registers of the codebook it copies with the stamps
they had there; nodes keep their ids, so a node id means the same code in every codebook.
Deleted nodes are not copied; a node whose parent is not copied is placed under its displayed
parent, with a new stamp.

### 4.7 Older versions

Older versions are converted when read (§1.2), one step at a time:

**Version 1** of this file had a map `views` of shared view definitions and no `setup`. Its
views are not kept; if any was not deleted, the conversion says so.

**Version 2** had one codebook: top-level members `codebook` (the node registers),
`root_children` and `consensus`, and no `uses`, `units[u].codebook` or `codebooks`. It is read as
a file whose `codebooks` has only the first codebook, `b_0000000000`, with those three members
as its `nodes`, `root_children` and `consensus`.

**Version 3** is version 4 whose `setup` has no `filters`.

**Version 4** had, instead of `units[u].comments`, a register of string `units[u].note`: one
note per coder and unit, `""` for none. It is read as that coder's comment on the unit,
posted and last written at the note's stamp, deleted if the note is `""`. Its id is the same
for every copy of the file, so two copies join as one comment: `m_` and the 64-bit FNV-1a hash
of the coder id, a 0 byte and the unit id (UTF-8), its 50 highest bits as 10 base32 characters,
highest first.

**Version 5** is `"2.0"`.

The app writes the current version only, so it replaces a coder's own older file when they open
the project; nothing but version 1's `views` is lost. An app of an earlier format version reports
such a file as made by a newer version and does not touch it, except that a 1.x app, which knows
only numbers, reports a `"2.0"` file as unreadable; it does not touch that either.

---

## 5. Reading a project: the effective state

### 5.1 Which files are read

Every regular file directly inside `coders/` whose name ends in `.json` and does not
start with `.` or `~`. File names are otherwise irrelevant. Each file is validated
independently (§4.4). Other files (for example browser swap files or `desktop.ini`) are
ignored.

### 5.2 Several files for one coder

Several valid files may carry the same `coder` id: the same person on two devices, a
sync client's "conflicted copy", a hand-made duplicate. They are **joined**: for every
register, the entry with the highest `(t, canonical bytes of v)` is kept.

Join is commutative, associative and idempotent.

### 5.3 Shared registers

For every register of a codebook (§4.6), separately for each codebook, and for the setup, the
**winner** across coders is the entry with the highest `(t, coder id, canonical bytes of v)`.

### 5.4 Codebook

The state is always read **through one codebook** (§5.9): the rules below use that codebook's
registers only.

1. **Nodes.** Every id that has at least one codebook register in any document is a node.
   Additionally, a code id that appears in some `codes` set or winning consensus set but
   has no register anywhere becomes a placeholder node named "(unknown code)", flagged,
   at top level; it still counts as a code. (Once anyone writes a register for it, it is
   an ordinary node, named "(unnamed)" until someone names it.)
2. **Defaults.** Registers nobody wrote take the defaults of §4.3.
3. **Parent links.** The parent of node *n* is the winning `parent` value if that is an
   existing group other than *n*; otherwise the top level.
4. **Parent cycles.** Each node has at most one parent link, so cycles are disjoint. In
   every cycle the **newest** link, by `(t, coder id, node id)`, is cancelled: that node
   is placed at top level and flagged. (A single app never creates a cycle, so the
   newest link in a cycle is always one of two concurrent moves; cancelling it leaves
   every older placement untouched.)
5. **Deletion.** A node is deleted iff its own winning `deleted` value is `true`.
   Deleting a group in the app writes `deleted` on the group and on everything beneath
   it that the user could see, with one stamp, so a subtree is deleted and restored as a
   unit, while a code somebody else added concurrently is *not* swept away.
6. **Merge links.** Code *a* is merged into code *b* iff the winning `merged_into` of *a*
   is an existing code *b* ≠ *a* and neither *a* nor *b* is deleted. Cycles are broken
   as in rule 4 (newest link cancelled).
   `resolve(a)` = nothing if *a* is deleted; otherwise the end of the chain of merge
   links starting at *a*.
7. **Live nodes.** A node is live iff it is not deleted and (it is a group, or it has no
   merge link).
8. **Displayed parent.** The displayed parent of a live node is its nearest ancestor
   (following parent links) that is not deleted, or the top level.
9. **Sibling order.** The children of a group (or of the top level) are its live nodes
   by rule 8, ordered: first those named in the winning `children` list (`root_children`
   for the top level), in list order, ignoring ids that are not live children; then the
   remaining ones by `(stamp of their winning parent register, or 0; node id)`.
   New nodes are not added to the list when created, so they appear at the end and two
   people adding codes to one group never overwrite each other.
10. **Color.** A node's color is its own winning `color` if non-null, otherwise the color
    of its displayed parent, recursively; top-level nodes without one have no color.

### 5.5 Codings, consensus, comments

- `codes(coder, unit)` = `{ resolve(x) : x in the coder's codes register for the unit }`
  minus nothing-results, if the unit's `codebook` register names the codebook read through;
  otherwise the unit is **coded with another codebook** and has no codes here (§5.9). This is
  the set shown, counted and exported.
- **A coder has coded a unit iff `codes(coder, unit)` is non-empty.** A unit whose only
  code is deleted is therefore not coded.
- `consensus(unit)` is computed the same way from the winning consensus register of the
  codebook read through.
- Comments and flags (the `discuss` register, shown as "Flag") are the coder's own registers.
- The comments on a unit are everyone's together, in threads: a comment answering none, or
  one that no file has, starts a thread; any other is in the thread of the one it answers, or
  of that one's. Threads are in the order they were posted, each followed by its replies in
  the order they were posted (ties by comment id). Deleted replies are not shown; a deleted
  comment that starts a thread is shown, as deleted, only while it has replies.

### 5.6 Setup and codes in the data

The setup is the value of the winning `setup` register if any coder file has one; otherwise
the one in `project.json`; otherwise the default.

If it has `codes`, one coder is added after everything above: named `label`, with the id slug
of `label` + `-` + the first of `0000`, `0001`, … that no coder file has. For each unit the
field's value is split at `separator`, names are trimmed and empty ones dropped, and each
name, compared without case, stands for

1. the code `names` gives for it, if that exists; otherwise
2. the code with that name, the first in displayed order, then codes no longer displayed by id;
3. otherwise for nothing, and it is reported.

Names are looked up in the codebook `codes.codebook`, or the first one if it is absent, and
these codes are coded with that codebook (§5.9): read through another codebook, this coder's
units count as coded with another codebook.

These pass through `resolve` (§5.4) like any coder's codes. This coder is never written to a
file. It is not added if a coder whose name is `label`, compared the same way, has coded a unit,
with any codebook.

### 5.7 Properties every reader must satisfy

The effective state

- does not depend on the order in which files are read;
- does not change if a file is read twice or duplicated;
- does not change if two documents of one coder are replaced by their join.

### 5.8 Worked cases

| Situation | Result |
|---|---|
| Alex renames a code while Bo deletes it | Both stand: the code is in the trash under the new name and can be restored. |
| Alex applies a code while Bo deletes it | The coding is stored but hidden; it returns if the code is restored. |
| Bo adds a code under a group while Alex deletes that group | Bo's code stays live and shows under the nearest live ancestor; it returns to the group if the group is restored. |
| Alex moves G1 into G2 while Bo moves G2 into G1 | The later of the two moves is cancelled; that group shows at top level, flagged, with the other inside it. Any later move clears the flag. |
| Alex merges A into B while Bo merges B into A | The later merge is cancelled; the earlier one stands. |
| Alex merges A into B while Bo deletes B | The merge link is ignored while B is deleted, so A stays live as itself. |
| Two edits carry the same stamp | Decided by coder id, then by value bytes. |
| Alex reorders a group while Bo adds a code to it | Alex's order applies; Bo's code appears at the end. |
| A coder file is missing | That coder's codings are absent. Shared registers fall back to the next-newest entry from someone else, or to defaults. Codes used but defined nowhere show as "(unknown code)". |
| A sync client leaves `alex-7f3a (conflicted copy).json` | It is joined with `alex-7f3a.json`. Alex's app folds it into its next save. The app never deletes it; it reports it as redundant once its content is contained in the main file. |
| A file is truncated or half-written | It fails validation and is reported. Readers keep the last valid content they saw for that file during the session. |
| One machine's clock is behind | No effect: stamps continue from the highest stamp seen. |
| One machine's clock is far ahead | Everyone's later stamps continue from that value, so edits made after seeing it still win. Readers warn, naming the file. Nothing is "healed". |


### 5.9 Codebooks

The project's codebooks are the first one, `b_0000000000`, every one some file has registers
for, and every one a coder uses or coded with, or that the setup's `codes` names. One that has
no registers anywhere (its file is missing) is shown as "(unknown codebook)".

- A codebook's `name`, `from` and `locked` are its winning registers. When it was made, and by
  whom, is the stamp and coder of the winning `from`; the first codebook has none.
- A coder **codes with** the codebook of their `uses`, or the first one. Codes are written with
  that codebook: `units[u].codes` together with `units[u].codebook`, one stamp.
- The app reads the state through the codebook the coder codes with, except where a screen
  counts with another one (`SPEC.md` §5.7).
- **Locked.** While the winning `locked` is `true`, the codebook is read as it was then: its
  node registers and `root_children` stamped after the winning `locked` are ignored. (They were
  written by someone who had not seen the lock yet.) Unlocking brings them back. Consensus is
  not locked. The app writes no node registers into a locked codebook.
- **Moving codes to another codebook.** A code written with codebook *A* stands in codebook *B*
  for `resolve_B(resolve_A(x))`, if that is a live code of *B*; otherwise it is **dropped**.
  Because a copy keeps node ids, unchanged, renamed, moved and merged codes come through, and
  codes *B* deleted or never had are dropped. When a coder starts coding with *B*, each of
  their codings that drops nothing is rewritten with *B*. The others stay with *A* until the
  coder changes them, which rewrites them with *B* and drops what does not come through.

### 5.10 Comparing and merging codebooks

- **History.** A codebook's lineage is itself and, following `from`, every codebook it came
  from. Two codebooks *a* and *b* **parted** at the earliest time any codebook in exactly one
  of their two lineages was made. A register of *a* stamped after that is a change *a* made
  since; registers copied keep their stamps, so a copy has made no changes until it is edited.
- **Comparing** an older and a newer codebook lists, per node: added (only in the newer one),
  deleted (only in the older one, or deleted in the newer), merged or unmerged, renamed,
  described, recolored, and moved to another displayed parent.
- **Merging** *a* and *b* makes a new codebook, `from` = `[a, b]`, with every node of either
  side:
  1. a node only one side has is taken if it was made after they parted (an addition); if it
     is older, the other side deleted it before the copy was made: it is left out, unless the
     first side changed it since, which is a conflict;
  2. a node one side deleted and the other changed since is a conflict on whether it is kept;
  3. each of `name`, `description`, `color`, `parent` and `merged_into` that differs is taken
     from the side that changed it since; if both did, it is a conflict;
  4. `children` and `root_children` are taken from the side that changed them since, else
     from *a*; they never conflict.

  Each conflict is settled by taking *a*'s or *b*'s part, or for a name or description, a
  text. Nothing is merged while a conflict is unsettled. The result's registers keep the stamps
  they had; texts written for a conflict get the merge's stamp. A `parent` or `merged_into`
  naming a node that is not in the result becomes `null`.

---

## 6. Writing a coder file

An app instance acting as coder *X*:

1. writes only `coders/X.json`. It never creates, changes or deletes any other file in an
   existing project. (It also never deletes redundant copies; it only reports them.)
2. writes the canonical form of: *X*'s in-memory registers joined with every valid
   on-disk document whose `coder` is *X*.
3. replaces the whole file, atomically where the platform allows.
4. **must not write** when any of these holds:
   - no identity has been chosen;
   - `coders/X.json` exists but its most recent read failed or failed validation
     (overwriting it could destroy recoverable work);
   - any document for *X* has a newer `version`.
5. writes only when the bytes would differ from the last content read from
   `coders/X.json` (or when that file does not exist).

Rule 5 covers three cases with one test: unsaved edits, a redundant copy that needs
folding in, and a file that some tool rolled back to an older version.

---

## 7. Codebook file

For carrying a codebook into another project. Produced by export, consumed by import.

```json
{
  "format": "annotation-station/codebook",
  "version": "2.0",
  "nodes": [
    {"kind": "group", "name": "Affect", "description": "", "color": "#e5a50a", "children": [
      {"kind": "code", "name": "Frustration", "description": "Expresses annoyance at the task.", "color": null},
      {"kind": "code", "name": "Joy", "description": "", "color": null}
    ]},
    {"kind": "code", "name": "None", "description": "Nothing applies.", "color": "#9a9996"}
  ]
}
```

- Contains live nodes only, in displayed order. No ids, no stamps, no authorship. Codes
  that are used but defined in no available coder file (§5.4 rule 1) are left out: there
  is nothing to carry.
- `color` is the node's own color; `null` means it inherits one or has none.
- All five members are required on groups; `children`, possibly empty, is on groups only.
- Importing creates **new** nodes with fresh ids, appended at top level in file order.
  Nothing is matched by name; importing twice creates duplicates. A node without a color
  stays without one (it does not get the next palette color).
- An import that would take the importing coder's file over a limit of §1.6 is refused.
- In 1.x this file was marked version 1; nothing else about it has changed.

---

## 8. Exports

All CSV exports are UTF-8 **with** BOM (so Excel detects the encoding), RFC 4180 quoting,
`\r\n` line endings, header row first. Undefined numbers are empty cells.

### 8.1 `codes.csv` (long format)

One row per applied code, for every coder and for the consensus layer.

| Column | Content |
|---|---|
| `unit_id` | Unit id |
| `coder` | Coder id, or `consensus` |
| `code` | Code name (after merges are resolved) |
| `group_path` | Names of the code's groups from the top, joined with ` / `; empty for a top-level code |

Rows are ordered by unit source order, then coder id (`consensus` last), then codebook
order.

### 8.2 `annotations.xlsx`

A workbook with two sheets. Every cell is written as a string, never as a formula.
`color` is the node's own color, empty if it has none.

| Sheet | Columns |
|---|---|
| `codes` | Exactly the columns and rows of `codes.csv` |
| `codebook` | `kind`, `name`, `group_path`, `description`, `color`; one row per live node in displayed order |

### 8.3 `agreement.csv`

| Column | Content |
|---|---|
| `row` | `code`, or `mean` / `min` / `max` / `exact_set` for the overall rows. In the first three the count columns are empty; `exact_set` uses the two percent agreement columns |
| `code`, `group_path` | For `code` rows |
| `scope` | `all units`, `units where: <filter>; …` (filters, groups one stays in and search in words) or `<n> selected units` |
| `coders` | Coder ids compared, joined with `;` |
| `units_in_scope`, `units_excluded_one_coder`, `units_excluded_no_coder` | Counts |
| `percent_agreement`, `pa_comparisons` | Value and number of pairwise comparisons |
| `cohen_kappa`, `cohen_pairs` | Mean over coder pairs, and number of pairs where it was defined |
| `fleiss_kappa`, `fleiss_units` | Value and number of units coded by all compared coders |
| `krippendorff_alpha`, `alpha_units` | Value and number of units with at least two codings |

The statistics are defined in `crates/core/ARCHITECTURE.md` §9.

### 8.4 `summary.csv`

| Column | Content |
|---|---|
| `kind`, `name`, `group_path` | The node |
| `source` | Coder id, or `consensus` |
| `scope` | As in `agreement.csv` |
| `units_in_scope`, `units_coded` | Units in scope, and how many of them the source coded (what the percentages on screen are of) |
| `total` | Units in scope carrying the code (for a group: any code beneath it) |
| `<field>=<value>`, one column per value of the chosen field | The same count restricted to units with that value; the column of units without a value is `<field>=` |

---

## 9. Project bundle (`.zip`)

A bundle is a zip of a project folder: the main way to keep a project and to pass it on.

```
project.json
data/units.json
coders/<coder-id>.json        one per coder, canonical, already joined
```

Reading a bundle accepts **only** these paths (anything else is an error), applies the
limits of §1.6 to the uncompressed sizes, and validates every file exactly as if it had
been read from a folder. Links, encrypted entries and repeated names are errors too. One invalid file refuses the whole bundle.

So that a project folder zipped by hand opens too, reading one

- looks for the files in one folder at the top of the archive, of any name, if `project.json`
  is not at the top itself; everything then has to be in that folder;
- passes over entries for that folder, `data/` and `coders/`;
- passes over what operating systems add, without reading it: `__MACOSX/…`, and `.DS_Store`,
  `Thumbs.db` and `desktop.ini` anywhere.

The app never writes any of these.

Writing a bundle takes `project.json` and `data/units.json` exactly as they are and each
coder's work as currently known, including changes not yet saved. A file in `coders/` that
cannot be read is left out, except for the last valid version read in the session; the app
says which files those are.

---

## 10. Versioning and reserved extensions

- The current version of every format (§1.2), `"2.0"`, is everything above. When versions
  change, and what a new one may change, is in `VERSIONING.md`.
- Every released version stays readable: a project of each is frozen in
  `crates/core/tests/fixtures/compat/` and must open in every later build (`TESTING.md`).
- **Span coding** is reserved as a later version of the coder format: one additional top-level
  member

  ```json
  "spans": { "s_…": {"t": 0, "v": {"unit": "…", "field": "…", "start": 0, "end": 0, "code": "c_…"} } }
  ```

  with `null` values meaning deleted. Earlier files simply lack the member, so their
  conversion step changes nothing but the version. Three guarantees of today's versions make this possible and must not be
  broken: unit ids and field names are stable; unit text is never transformed after
  import; the shape of whole-unit `codes` never changes.
- **Encryption** of project files is not part of any version yet. If added it will be a
  new `format` tag wrapping these documents, not a change to them.
