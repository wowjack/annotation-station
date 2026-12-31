# On-disk formats

This document is normative and serves as the ground truth.

A project is a few files. Everything Annotation Station knows about a study is in them as
plain, human-readable JSON. There is no database and no server, and nothing else that matters
for correctness. The files are kept in the browser while someone works, and are passed on
together as one `.zip` (§9).

```
project.json               written once, when the project is created
data/
   d_2m9x1q4f8k.json       written once, when these rows were added
coders/
   alex-7f3a.json          written only by Alex's app
   bo-91be.json            written only by Bo's app
```

Two rules shape everything below:

1. **One writer per file.** The only file an app instance ever changes is the coder file of
   the person using it. Adding rows to the data makes a new file, which nobody changes
   afterwards. Two copies of a project therefore never differ in a file that two people wrote
   to.
2. **State is a function of the files.** The effective project state (which rows there are,
   codebook, setup, consensus, everyone's codings) is computed from the files. There is no
   operation log and no history to replay.

---

## 1. Conventions

### 1.1 Encoding

JSON, UTF-8 without BOM, `\n` line endings, exactly one trailing newline.

### 1.2 Format tag and version

Every file begins with two members:

```json
"format": "annotation-station/<kind>", "version": "1.0"
```

`version` is the **format version**, `"major.minor"`: the app release that last changed any of
the formats (`VERSIONING.md`). All kinds of file share it; the current one is `"1.0"`.

A reader checks these **before anything else**:

- unknown `format` → reject: "not an Annotation Station file";
- `version` newer than the reader's format version → reject: "saved by Annotation Station
  *x.y*, which is newer than this one; reload the page";
- a `version` that is not `"major.minor"` (digits, no leading zeros, 1.0 or later) → reject;
- otherwise parse strictly. **Unknown members are errors**, never silently ignored.

Every change to a format, including a purely additive one, gives a new format version.

### 1.3 Identifiers

| Kind | Form | Example | Notes |
|---|---|---|---|
| project | `p_` + 10 chars | `p_4f8k2m9x1q` | |
| group | `g_` + 10 chars | `g_2b7d9k3mzz` | The prefix *is* the kind |
| code | `c_` + 10 chars | `c_5k2m9x1qab` | The prefix *is* the kind |
| codebook | `b_` + 10 chars | `b_7q2w4e6r8t` | The project's first codebook is always `b_0000000000` |
| batch | `d_` + 10 chars | `d_2m9x1q4f8k` | Rows of data that were added together (§3) |
| comment | `m_` + 10 chars | `m_5k2m9x1qab` | Unique among all comments of the project |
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
{"c": 281637405, "t": 1796400912345, "v": <value>}
```

- `v` is the value.
- `t` is the **stamp**: an integer from 1 to 8 640 000 000 000 000.
- `c` says in which of the author's copies of the project it was written: a **copy number** of nine
  digits. It is left out for the copy in which they joined the project, which is number 0.

Stamps are assigned by the app, one per command (one user action):

```
t = max( now_ms,
         highest stamp in any file loaded so far + 1,
         highest stamp this session has issued + 1 )
```

All registers written by one command carry the same stamp. Consequences:

- an edit made after *seeing* another edit always has a higher stamp, regardless of how
  wrong either machine's clock is;
- edits made without seeing each other are ordered by wall clock when clocks are sane,
  and arbitrarily but deterministically otherwise.

The author of a register is not stored in it: it is the `coder` of the file it is in.

A person can go on in another copy of the project, for example on a second computer. The app draws
the number of such a copy by chance when they first say who they are in it, and remembers it there.
It draws a new one if that is lost, or if an earlier state of the project is restored: what was
done since can have been passed on already.

### 1.5 Canonical form

Coder files are always written in canonical form, so that the same state always yields
the same bytes (which makes "has this file changed?" a byte comparison and keeps
diffs small):

- top-level members in the order shown in §4.1, one per line, not indented;
- every map sorted by key (byte order);
- one entry of `copies`, `units`, `code_comments`, `noticed`, `rows`, `batches`, `nodes`,
  `consensus` and of the maps in `left_out` per line, not indented;
- a register that is absent is left out, and so is an empty map, except that `units`,
  `codebooks`, `nodes` and `consensus` are then written as `{}` on the member's line;
- each entry of `codebooks` starts on its own line with its id and `{`, then has its members
  one per line in the order `name`, `from`, `deleted`, `locked`, `root_children`, `nodes`,
  `consensus`, and ends with `}` on a line of its own; so does each entry of `left_out`, in the
  order `all`, `units`, `comments`;
- inside a register, `c`, `t`, `v`; other object members in byte order of their names;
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
| Cells read from a source file | 10 000 000, counting empty cells left of filled ones, and each empty row above filled ones as one |
| Units in a project, those left out included | 20 000 (design target: 5 000) |
| Values in a project (units × fields) | 10 000 000 |
| Data files in a project | 100 |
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
  "version": "1.0",
  "project": "p_4f8k2m9x1q",
  "name": "Intro CS reflections, Fall 2026",
  "created": 1796400000000,
  "app": "1.0.0",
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
| `project` | Project id. Every other file of the project must carry the same id. |
| `name` | Display name. |
| `created` | Creation time, ms since the Unix epoch. |
| `app` | App version that created the project. |
| `setup` | What the columns of the data are for (`SPEC.md` §6.1). `codes` is an object or `null`; its `names` maps a name in the data to the code id it means. In a coder file's `setup`, `codes` can also have `codebook`, the codebook whose names the field uses (§5.6); the app never writes it into `project.json`, which is made when the project has one codebook. `filters`, the filters everybody starts with (`SPEC.md` §6.2), is left out when there are none. |

A project whose setup names fields that its data (§5.11) does not have is refused.

The setup belongs to nobody. A coder who changes it writes a `setup` register into their own
file, and that counts over the one here (§5.6), whenever it was made.

Layout, as written by the app: two-space indentation; objects one member per line; lists and
the parts of the setup on one line with `", "` and `": "` separators, except that its `show` has
one entry per line. `filters`, if any, comes last. Readers accept any JSON layout; the header
check of §1.2 also requires the file to be a JSON object.

---

## 3. `data/<batch-id>.json`

A **batch**: rows that were added to the project together, from one import. A project is
created with one and can get more. The file is written once and never modified, so two copies
of a project never have different files for the same batch.

```json
{
  "format": "annotation-station/data",
  "version": "1.0",
  "project": "p_4f8k2m9x1q",
  "batch": "d_6p8r0s2t4v",
  "added": 1796401150000,
  "by": "bo-91be",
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
    "sources": [{"name": "survey.xlsx", "size": 48213, "modified": 1796300000000}]
  },
  "fields": ["ResponseId", "condition", "question", "response"],
  "units": [
    {"id": "R_1a2b|Q1", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q1", "response": "I was confused by the loop."}},
    {"id": "R_1a2b|Q2", "fields": {"ResponseId": "R_1a2b", "condition": "A", "question": "Q2", "response": "More worked examples."}}
  ]
}
```

| Member | Meaning |
|---|---|
| `batch` | Batch id. The file is named after it. |
| `added` | When it was added: a stamp (§1.4), so later than every batch its author knew of. |
| `by` | The coder who added it. Absent for the batch the project was created with, before anybody chose who they are. |
| `import` | The **import recipe**: which importer, with which options, read which source files. It is provenance; the app never re-runs it. |
| `import.options` | Every option that has a value, **defaults included** (so the recipe is complete without knowing a given app version's defaults); optional options left unanswered are absent. Text answers are stored without surrounding whitespace. |
| `import.sources` | One entry per source file (exactly one so far): file name, size in bytes, last modification time in ms since the Unix epoch. All three are required. |
| `fields` | Every field name, in display order; at least one, each non-empty, no repeats. Every unit in the file has exactly these fields. If units got other values with a file that did not have all fields of the project, the others come after those of the file, with the values that the units had. |
| `units` | One per line, in the order the importer produced them. In a batch that was added later, only those that the project did not have, or that got other values with it (`SPEC.md` §2.7). |

- Unit ids are unique within the file. Another batch can have the same ones, for example with
  corrected text; §5.11 says which one counts.
- If the source file has no ids, a unit is called by its row: `r5`. In a batch that was added later
  this comes after eight hexadecimal digits of a hash of all fields, ids and values that the
  importer produced, and `|`: `5f2c9a1e|r5`. So the same file always gives the same ids, and another
  one gives others.
- All field values are strings. They are stored exactly as imported and are **never
  transformed afterwards** (this is what will keep character offsets valid when span
  coding is added).

Layout, as written by the app: that of `project.json`, with `options` in byte order of their
keys and one per line, and `sources` on one line. Each unit is on one line, with its values in
the order of `fields` and with `", "` and `": "` separators, exactly as in the example. Readers
accept them in any order but reject a missing, extra or repeated one.

---

## 4. `coders/<coder-id>.json`

### 4.1 Example

```json
{
"format": "annotation-station/coder",
"version": "1.0",
"project": "p_4f8k2m9x1q",
"coder": "alex-7f3a",
"name": {"t":1796400000000,"v":"Alex"},
"uses": {"t":1796401000000,"v":"b_7q2w4e6r8t"},
"copies": {
"0": 1796401300000,
"281637405": 1796400912345
},
"units": {
"R_1a2b|Q1": {"codebook":{"t":1796400845123,"v":"b_0000000000"},"codes":{"t":1796400845123,"v":["c_5k2m9x1qab","c_8h3n4p7rcd"]},"comments":{"m_8h3n4p7rcd":{"t":1796400960000,"v":{"posted":1796400950000,"reply_to":"m_2b7d9k3mzz","text":"Agreed: Joy."}}}},
"R_1a2b|Q2": {"checked":{"t":1796401300000,"v":true},"codebook":{"t":1796401100000,"v":"b_7q2w4e6r8t"},"coded":{"t":1796401100000,"v":1796400950000},"codes":{"t":1796401100000,"v":[]},"comments":{"m_5k2m9x1qab":{"c":281637405,"t":1796400912345,"v":{"posted":1796400912345,"text":"sarcasm?"}}},"flag":{"c":281637405,"t":1796400900001,"v":true},"noticed":{"t":1796401200000,"v":"d_6p8r0s2t4v"}}
},
"code_comments": {
"c_5k2m9x1qab": {"m_3c8e0k4n7q":{"t":1796400930000,"v":{"posted":1796400930000,"text":"Does relief count?"}}}
},
"noticed": {
"c_8h3n4p7rcd": {"description":{"t":1796401200000,"v":1796400700000}}
},
"setup": {"t":1796400300000,"v":{"codes":{"field":"response","label":"Suggested","names":{"Delight":"c_5k2m9x1qab"},"separator":","},"filters":[{"kind":"disagreement"}],"group_by":["question"],"layout":"focus","order":{"keys":[{"descending":false,"field":"ResponseId"}],"kind":"sorted"},"page_size":50,"show":[{"field":"response","options":{},"renderer":"text","table":true}]}},
"independent": {"t":1796400310000,"v":true},
"rows": {
"R_1a2b|Q1": {"t":1796401200000,"v":{"batch":"d_2m9x1q4f8k","counts":true}}
},
"batches": {
"d_6p8r0s2t4v": {"t":1796401250000,"v":true}
},
"left_out": {
"bo-91be": {
"all": {"t":1796400970000,"v":0},
"units": {
"R_1a2b|Q1": {"t":1796401200000,"v":1796400800000}
},
"comments": {
"m_2b7d9k3mzz": {"t":1796401210000,"v":1796400940000}
}
}
},
"codebooks": {
"b_0000000000": {
"locked": {"t":1796400990000,"v":true},
"root_children": {"t":1796400500000,"v":["g_2b7d9k3mzz"]},
"nodes": {
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"made":{"t":1796400100000,"v":"alex-7f3a"},"name":{"t":1796400100000,"v":"Joy"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_8h3n4p7rcd": {"made":{"t":1796400150000,"v":"alex-7f3a"},"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"made":{"t":1796400050000,"v":"alex-7f3a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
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
"c_1n6s0v3w8y": {"made":{"t":1796401060000,"v":"alex-7f3a"},"merged_into":{"t":1796401070000,"v":"c_8h3n4p7rcd"},"name":{"t":1796401060000,"v":"Annoyed"},"parent":{"t":1796401060000,"v":"g_2b7d9k3mzz"}},
"c_5k2m9x1qab": {"color":{"t":1796400100000,"v":null},"made":{"t":1796400100000,"v":"alex-7f3a"},"name":{"t":1796401050000,"v":"Delight"},"parent":{"t":1796400100000,"v":"g_2b7d9k3mzz"}},
"c_6t9w2y5b8e": {"deleted":{"t":1796401090000,"v":true},"made":{"t":1796401080000,"v":"alex-7f3a"},"name":{"t":1796401080000,"v":"Calm"},"parent":{"t":1796401080000,"v":null}},
"c_8h3n4p7rcd": {"description":{"t":1796401055000,"v":"Blocked by the task."},"made":{"t":1796400150000,"v":"alex-7f3a"},"name":{"t":1796400150000,"v":"Frustration"},"parent":{"t":1796400150000,"v":"g_2b7d9k3mzz"}},
"g_2b7d9k3mzz": {"children":{"t":1796400400000,"v":["c_8h3n4p7rcd","c_5k2m9x1qab"]},"color":{"t":1796400050000,"v":"#e5a50a"},"made":{"t":1796400050000,"v":"alex-7f3a"},"name":{"t":1796400050000,"v":"Affect"},"parent":{"t":1796400050000,"v":null}}
},
"consensus": {}
},
"b_9m1q4f8k2x": {
"deleted": {"t":1796401260000,"v":true},
"nodes": {},
"consensus": {}
}
}
}
```

### 4.2 Members

| Member | Type | Meaning |
|---|---|---|
| `project` | project id | Must equal `project.json`'s. |
| `coder` | coder id | Whose document this is. The file is named after it. |
| `name` | register of string | Display name. |
| `copies` | map copy number → stamp | Up to which stamp this document has what its coder did in each of their copies of the project (§1.4, §5.14). Absent as long as they have only one: then it has all of it up to its latest stamp. |

**Personal**: what this coder did.

| Member | Type | Meaning |
|---|---|---|
| `uses` | register of codebook id | The codebook this coder codes with; the first one if absent. |
| `units` | map unit id → unit registers | Their work on each unit, as follows. |
| `units[u].codebook` | register of codebook id | The codebook `codes` was written with. Written with the same stamp as `codes`; the first codebook if absent. |
| `units[u].codes` | register of a set of code ids, or `null` | The whole set of codes this coder applies to the unit. `[]` says that they looked at it and nothing applies; `null`, that they have not coded it (any more). |
| `units[u].coded` | register of a stamp | Written with the same stamp as `codes` if these were only carried over to another codebook: when they had last looked at the unit (§5.13). |
| `units[u].comments` | map comment id → register of a comment | Their comments on the unit (below). |
| `units[u].flag` | register of boolean | Their flag. |
| `units[u].checked` | register of boolean | They looked at their coding again and found it right; `false` takes that back (§5.13). |
| `units[u].noticed` | register of batch id | At `t`, they learned that the unit is as this batch has it (§5.13). |
| `code_comments` | map node id → map comment id → register of a comment | Their comments on each code and group, whatever the codebook. |
| `noticed` | map code id → noticed registers (below) | When they learned of changes of codes (§5.13). |

**Shared**: what this coder decided for everybody. For each of these registers, the latest one in
any coder's file counts (§5.3).

| Member | Type | Meaning |
|---|---|---|
| `setup` | register of a setup | What the columns are for, if this coder changed it (`SPEC.md` §6.1). |
| `independent` | register of boolean | Whether units are coded independently (`SPEC.md` §4.11). |
| `rows` | map unit id → register of `{"batch": batch id, "counts": boolean}` | Which batch's version of a unit counts, or would if the unit did: with `false` it is left out (§5.11). |
| `batches` | map batch id → register of boolean | `false`: the batch is left out (§5.11). |
| `left_out` | map coder id → left-out registers (below) | What of that coder's work does not count (§5.12). |
| `codebooks` | map codebook id → codebook registers (§4.6) | Edits this coder made to each codebook. |

All members after `name` are optional; absent maps are equivalent to empty maps.

A **comment** is an object, kept in its author's file only, so only they can change it:

| Member | Type | Meaning |
|---|---|---|
| `text` | string | What it says; `""` once deleted. |
| `reply_to` | comment id | Optional. The comment it answers, which may be another coder's. Replies are one level deep: the app answers the first comment of a thread, even when replying to a reply. |
| `posted` | stamp | When it was first posted. Kept when it is edited, so the register's `t` later than `posted` means "edited". |
| `deleted` | boolean | Optional, `false` if absent. A deleted comment is kept so its replies keep their thread. |

In §4.1, Alex's comment on `R_1a2b|Q1` answers comment `m_2b7d9k3mzz`, from another coder's
file; it was posted at `1796400950000` and edited at `1796400960000`. The comment and the flag on
`R_1a2b|Q2` are from Alex's second computer.

The **noticed registers** of a code have the members `made`, `name`, `description`, `merged_into`
and `deleted`, all optional. Each is a register of a stamp: at `t`, this coder learned of the code's
register of that name with the stamp `v`. In §4.1, somebody described "Frustration" anew at
`1796400700000`, and Alex got to see it with a merge at `1796401200000`. The value of `made` can be
`0` instead: they always knew the code.

The **left-out registers** of a coder are

| Member | Type | What of this coder's work it is about |
|---|---|---|
| `all` | register of a stamp or `0` | Everything |
| `units[u]` | register of a stamp or `0` | Their codes and flag on unit `u` |
| `comments[m]` | register of a stamp or `0` | Their comment `m` |

Its value says up to which stamp that work does not count; with `0`, all of it counts again.

### 4.3 Node registers

| Register | On | Value | Default if nobody wrote it |
|---|---|---|---|
| `made` | groups, codes | Who made it, a coder id. Written once; its stamp is when. | unknown |
| `name` | groups, codes | string | `"(unnamed)"` |
| `description` | groups, codes | string | `""` |
| `color` | groups, codes | `"#rrggbb"` (lowercase hex) or `null` = inherit from parent | `null` |
| `parent` | groups, codes | group id, or `null` = top level | `null` |
| `deleted` | groups, codes | boolean | `false` |
| `merged_into` | groups, codes | on a group a group id, on a code a code id, or `null` | `null` |
| `children` | groups only | ordered list of node ids | `[]` |

### 4.4 Validation

A coder file is accepted only if **all** of the following hold; otherwise the whole file is
rejected, and with it the project (§5.1). Nothing is ever partially used:

- size within the limit; valid UTF-8; valid JSON; `format` and `version` as in §1.2;
- no unknown members anywhere;
- `project` equals the project's id, and the file's name is its `coder` + `.json`;
- every id matches its pattern (§1.3); every key of `codebooks` starts with `b_`, every key of
  `nodes` with `g_` or `c_`;
- `from` has no duplicates and does not name its own codebook; a codebook has at most the
  limit's number of nodes; the first codebook has no `deleted`;
- every unit id used as a key is in one of the project's data files (§3), and so is every
  batch id; a unit's `rows` and `noticed` name a batch that has the unit;
- every stamp is an integer in range; so are the values of `coded` and of a code's `noticed`
  registers, which are no later than their `t`; only that of `made` can be 0. The values of
  `left_out` registers are 0 or no later than their `t`;
- `c` is a number from 100 000 000 to 999 999 999. If a register has one, or if there is `copies`,
  then `copies` has the number that each register was written in (`0` for one without `c`) with a
  stamp no earlier than the register's;
- `codes` and consensus values are `null` or contain only `c_` ids, without duplicates;
- `parent` is `null` or a `g_` id; `merged_into` is `null` or an id of the same kind as the
  node's; `children` appears only on `g_` nodes and has no duplicates;
- `color` is `null` or matches `^#[0-9a-f]{6}$`;
- strings respect the limits in §1.6; names (of coders and nodes) contain no control
  characters; comments and descriptions may contain line breaks and tabs but no other
  control characters;
- a comment id is used once in all coder files together, also in those of two copies that are merged:
  one of two comments with the same id would hide the other; a comment's `posted` is a stamp no later
  than its register's `t`; it does not answer itself; a deleted comment has text `""`, any other has
  1–10 000 characters, not only spaces;
- `root_children` has no duplicates;
- the setup is valid and names only fields that the project's data has (§5.11).

Referencing a node id that no file defines is **not** a validation error (the defining
file may be missing); §5.4 says how such references are shown.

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
| `deleted` | register of boolean | Whether it is deleted (§5.9). Never on the first codebook. |
| `locked` | register of boolean | Whether it is locked (`SPEC.md` §5.7). |
| `root_children` | register of list of node ids | Order of the top-level nodes. |
| `nodes` | map node id → node registers (§4.3) | Edits of this codebook's codes and groups. |
| `consensus` | map unit id → register of a set of code ids, or `null` | The team-agreed set for a unit, in this codebook. `[]`: agreed that nothing applies. `null`: cleared. |

All members are optional. Whoever copies a codebook writes its registers with the stamps that they
had there. Nodes keep their ids, so a node id means the same code in every codebook.
Deleted nodes are not copied, and `deleted: false` is only where a node has no other register. A
node whose parent is not copied is placed under its displayed parent, and a merge that does not
count (§5.4 rule 6) becomes none, each with a new stamp.

---

## 5. Reading a project: the effective state

### 5.1 Which files are read

All of them. If `project.json` or every data file is missing, or any file is invalid, the
project is not opened: nobody should go on without noticing that somebody's work is not there.

### 5.2 Two documents of one coder

Two copies of a project can hold different documents of the same coder: an older and a newer
one, or two that the same person wrote on two devices. They are **joined**: for every
register, the entry with the highest `(t, c, canonical bytes of v)` is kept, and in `copies` the
later stamp for every number. A document without `copies` then counts as one that has its latest
stamp for the number 0; if neither has it, nor does what comes out.

Join is commutative, associative and idempotent. Two copies of a project are put together by
joining the two documents of each coder and taking the data files of both.

### 5.3 Shared registers

For every shared register (§4.2), separately for each codebook, node, unit, batch and coder it is
about, the **winner** across coders is the entry with the highest
`(t, coder id, canonical bytes of v)`.

### 5.4 Codebook

The state is always read **through one codebook** (§5.9): the rules below use that codebook's
registers only.

1. **Nodes.** Every id that has at least one codebook register in any document is a node.
   Additionally, a code id that appears in some `codes` set or winning consensus set but
   has no register anywhere becomes a placeholder node named "(unknown code)", flagged,
   at top level; it still counts as a code. (Once anyone writes a register for it, it is
   an ordinary node, named "(unnamed)" until someone names it.)
2. **Defaults.** Registers nobody wrote take the defaults of §4.3.
3. **Parent links.** The parent of node *n* is the group its winning `parent` names, or the one
   that group is merged into (rule 6); the top level if there is no such group or it is *n*.
4. **Parent cycles.** Each node has at most one parent link, so cycles are disjoint. In
   every cycle the **newest** link, by `(t, coder id, node id)`, is cancelled: that node
   is placed at top level and flagged. So is a group whose parent is merged into it. (A single
   app never creates a cycle, so the newest link in a cycle is always part of one of two
   concurrent changes; cancelling it leaves every older placement untouched.)
5. **Deletion.** A node is deleted iff its own winning `deleted` value is `true`.
   Deleting a group in the app writes `deleted` on the group and on everything beneath
   it that the user could see, with one stamp, so a subtree is deleted and restored as a
   unit, while a code somebody else added concurrently is *not* swept away.
6. **Merge links.** Node *a* is merged into node *b* iff the winning `merged_into` of *a*
   is an existing node *b* ≠ *a* of the same kind and neither *a* nor *b* is deleted. Cycles are
   broken as in rule 4 (newest link cancelled).
   `resolve(a)` = nothing if *a* is deleted; otherwise the end of the chain of merge
   links starting at *a*.
7. **Live nodes.** A node is live iff it is not deleted and has no merge link.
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

What is left out (§5.11, §5.12) is passed over in everything below.

- `codes(coder, unit)` = `{ resolve(x) : x in the coder's codes register for the unit }`
  minus nothing-results, if the unit's `codebook` register names the codebook read through;
  otherwise the unit has no codes here, and is **coded with another codebook** (§5.9) if the coder
  has coded it by the next rule, read through that one. This is the set shown, counted and
  exported.
- **A coder has coded a unit** iff `codes(coder, unit)` is non-empty, or their register is `[]`:
  they looked at the unit and **nothing applies**. A unit whose only code is deleted is
  therefore not coded, and neither is one whose register is `null`.
- `consensus(unit)` is computed the same way from the winning consensus register of the
  codebook read through, and there is one under the same condition.
- Comments and flags are the coder's own registers.
- The comments on a unit are everyone's together, in threads: a comment answering none, or
  one that is not there, starts a thread; any other is in the thread of the one it answers,
  however long the chain. If comments answer each other in a circle (no app writes that), the
  earliest of them, by `(posted, comment id)`, starts the thread. Threads are in the order they
  were posted, each followed by its replies in
  the order they were posted (ties by comment id). Deleted replies are not shown; a deleted
  comment that starts a thread is shown, as deleted, only while it has replies.
- The comments on a code or group are, in the same way, everyone's on it and on the nodes that are
  merged into it.

### 5.6 Setup and codes in the data

The setup is the value of the winning `setup` register if any coder file has one; otherwise
the one in `project.json`.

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

- does not depend on the order in which files are read, or in which copies of a project were put
  together;
- does not change if a coder's document is joined with itself or with an older one.

### 5.8 Worked cases

| Situation | Result |
|---|---|
| Alex renames a code while Bo deletes it | Both stand: the code is in the trash under the new name and can be restored. |
| Alex applies a code while Bo deletes it | The coding is stored but hidden; it returns if the code is restored. |
| Bo adds a code under a group while Alex deletes that group | Bo's code stays live and shows under the nearest live ancestor; it returns to the group if the group is restored. |
| Alex moves G1 into G2 while Bo moves G2 into G1 | The later of the two moves is cancelled; that group shows at top level, flagged, with the other inside it. Any later move clears the flag. |
| Alex merges A into B while Bo merges B into A | The later merge is cancelled; the earlier one stands. |
| Alex merges A into B while Bo deletes B | The merge link is ignored while B is deleted, so A stays live as itself. |
| Alex merges group G1 into G2 while Bo adds a code to G1 | Bo's code shows under G2. It goes back to G1 if the merge is undone. |
| Alex merges G1 into G2, which is inside a group that Bo moves into G1 | A cycle: Bo's move is the newest link in it and is cancelled. |
| Alex leaves out Bo's coding of a unit while Bo changes it | Bo's new coding counts: Alex left out the one she knew. |
| Bo leaves out a batch while Alex codes its units | Alex's codings are stored but hidden; they return if the batch does. |
| Alex and Bo each add rows with an id that was there | The version in the later batch counts, until somebody chooses the other. |
| Two edits carry the same stamp | Decided by coder id, then by value bytes. |
| Alex reorders a group while Bo adds a code to it | Alex's order applies; Bo's code appears at the end. |
| A coder file is missing | That coder's codings are absent. Shared registers fall back to the next-newest entry from someone else, or to defaults. Codes used but defined nowhere show as "(unknown code)". |
| Alex codes on two devices | The two documents are joined: of each register, the later change. |
| A file is truncated | It fails validation, and the project is not opened. |
| One machine's clock is behind | No effect: stamps continue from the highest stamp seen. |
| One machine's clock is far ahead | Everyone's later stamps continue from that value, so edits made after seeing it still win. The app warns, naming the coder. Nothing is "healed". |


### 5.9 Codebooks

The project's codebooks are the first one, `b_0000000000`, every one some file has registers
for, and every one a coder uses or coded with, or that `codes` names in the setup that counts
(§5.6). One that has no registers anywhere (its file is missing) is shown as "(unknown codebook)".

- A codebook's `name`, `from`, `deleted` and `locked` are its winning registers. When it was made,
  and by whom, is the stamp and coder of the winning `from`; the first codebook has none.
- A coder **codes with** the codebook of their `uses`, or the first one. Codes are written with
  that codebook: `units[u].codes` together with `units[u].codebook`, one stamp.
- The app reads the state through the codebook the coder codes with, except where a screen
  counts with another one (`SPEC.md` §5.7).
- **Locked.** While the winning `locked` is `true`, the codebook is read as it was then: its
  node registers and `root_children` stamped after the winning `locked` are ignored. (They were
  written by someone who had not seen the lock yet.) Unlocking brings them back. Consensus is
  not locked. The app writes node registers into a locked codebook only when merging, together
  with a new `locked` register of the same stamp.
- **Deleted.** A codebook whose winning `deleted` is `true` is offered for nothing but restoring it.
  Everything made with it stays, and whoever codes with it still does until they choose
  another one. The app lets nobody delete the codebook they code with.
- **Moving codes to another codebook.** A code written with codebook *A* stands in codebook *B*
  for `resolve_B(resolve_A(x))`, if that is a live code of *B*; otherwise it is **dropped**.
  Because a copy keeps node ids, unchanged, renamed, moved and merged codes come through, and
  codes *B* deleted or never had are dropped. When a coder starts coding with *B*, each of
  their codings that drops nothing is rewritten with *B*, with the codes `resolve_A(x)`, so that
  it stays known what is merged in *B* only. The others stay with *A* until the coder changes
  them, which rewrites them with *B* and drops what does not come through.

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
  1. a node only one side has is taken if it was `made` after they parted (an addition); if it
     is older, the other side deleted it before the copy was made: it is left out, unless the
     first side changed it since, which is a conflict;
  2. a node one side deleted and the other changed since is a conflict on whether it is kept;
  3. each of `name`, `description`, `color`, `parent` and `merged_into` that differs is taken
     from the side that changed it since; if both did, it is a conflict; if neither did, as where
     a copy says anew where a node shows (§4.6), it is taken from the side that wrote it later,
     and is a conflict if both wrote it at the same time;
  4. `children` and `root_children` are taken from the side that changed them since, else
     from *a*; they never conflict.

  Each conflict is settled by taking *a*'s or *b*'s part, or for a name or description, a
  text. Nothing is merged while a conflict is unsettled. The result's registers keep the stamps
  they had; texts written for a conflict get the merge's stamp. A `parent` naming a group that is not
  in the result becomes the nearest group around it that is, going by the later `parent` of each of
  them, or `null` if there is none. A `merged_into` naming a node that is not in the result becomes
  `null`.

### 5.11 The data

Which units there are, and with which values, follows from the data files (§3) and the winning
`batches` and `rows` registers.

1. Batches are in the order of `(added, batch id)`. One **counts** unless its winning `batches`
   register is `false`.
2. The fields are those of every batch, counting or not, in the order they first appear. A unit
   has `""` for a field its batch does not have.
3. The units are those of the batches that count, in the order they first appear (**source
   order**), except those whose winning `rows` register says that they do not count.
4. A unit that several of these batches have is as the batch named by its winning `rows` register
   has it, if that is one of them; otherwise as the last of them has it. Whoever leaves a unit out
   names the batch as which it counted, so that it comes back as it was.

Any other unit of a batch is **left out**. So is everything about it: codings, consensus, comments
and flags stay in the files, and count again when the unit does.

### 5.12 What is left out of a coder's work

For coder *C*, let `all`, `units[u]` and `comments[m]` be the values of the winners of the registers
under `left_out[C]` in every coder's file, `0` for those nobody wrote. *C*'s `codes` and `flag`
registers of unit *u* are left out iff their stamps are not later than `all` or not later than
`units[u]`; their comment *m*, iff its stamp is not later than `all` or not later than
`comments[m]`.

- Work that is left out does not count and is not shown, except in the list of what is left out.
  Nobody loses it: it stays in *C*'s file, and `0` brings it back. If all of *C*'s work was left
  out and is brought back, the codings and comments that were also left out singly still are.
- When *C* changes a coding, it has a later stamp, so it counts again. The app starts it from no
  codes, not from those that were left out.
- A comment that is left out keeps the place of its replies, as a deleted one does (§5.5). None
  can be answered while it is deleted or left out.
- The same holds for one's own work.

### 5.13 What a coder should look at again

Codes that are added, described anew, merged or deleted after a unit was coded can change how one
would code it, and so can other values of the unit (`SPEC.md` §4.12). A change of somebody else can
be older than one's coding and still be news. So the `noticed` registers of coder *X* say of what
*X* learned (`v`: the code's register with this stamp, or the version of a unit in this batch), and
when (`t`).

**Writing them.** The app does so with the same stamp as what brings the news, but never what the
register already says:

- When *X* makes a code in the codebook that *X* codes with, `made`; when *X* merges or deletes one
  there, `merged_into` or `deleted`; when *X* puts another description in the place of one,
  `description`.
- When *X* takes in another copy of the project or starts coding with another codebook, the codes
  that were live in the codebook *X* coded with are compared with those that are live in the one *X*
  codes with then. Each of the former is now deleted, or has become the live code at the end of its
  merge links:
  - a live code that none of them has become is new: `made`;
  - one that is deleted: `deleted`;
  - one that has become the same code as another one: `merged_into`;
  - any other has become a code that is its own, though perhaps under another id: where that one has
    another name, or another description that is not empty, its `name` or `description`. If the id is
    another one, each of its `made`, `name` and `description` that is no news by this gets the value
    that this register of the former code has, if that still is the stamp of the winning register.
- When a code that was live no longer is, by any of these, `made` with the value `0`, unless there is
  one. If the code comes back later, it is not new to *X*.
- When another version of a unit counts, with other values, and *X*'s `codes` for it are not `null`,
  `units[u].noticed`. The values are compared with those that *X* had before them when they last
  looked at the unit (*s* below), in whichever of the two copies that was. If no batch that has the
  unit counted then, these are those of the one that was left out last. A batch that *X* has
  learned of since *s* is not written again.

**Reading them.** Let *s* be when *X* last looked at a unit: the stamp of its `checked` register, if
that says `true` and is no earlier than that of `codes`; otherwise the value of `coded`, if that has
the same stamp as `codes`; otherwise the stamp of `codes`. The unit is to be looked at again iff
*X*'s `codes` for it are not `null`, were written with the codebook read through and are not left out
(§5.12), and one of these registers has the stamp *s* or a later one, while its value still is the
stamp of the winning register, or the batch whose version counts:

- `made`, of a live code;
- for each code in the unit's `codes`: if it is deleted, its `deleted`; otherwise its `merged_into`
  and that of each one on the way to the code it counts as, and `name` and `description` of that one;
- `units[u].noticed`.

If the value of `made`, `name` or `description` of a code *c* is the stamp of another code's winning
register, where that code counts as *c* and its `noticed` register has the same value, then what
counts is the earlier of the two stamps: *X* learned of it when the code had another id.

When *X* starts coding with another codebook, `codes` are written anew that nobody looked at. If
*X* has learned of anything since *s*, of the unit or of any code, `coded` keeps the *s* it had.

### 5.14 Taking in another copy

When *X* takes in another copy of the project, the two are joined (§5.2). What *X* decided about it
(`SPEC.md` §3.8) is written on top, into *X*'s document only, with one stamp that is later than any
in either copy. Both copies must have the same `project.json`, and a batch that both have must be
the same in both.

**Knowing.** A document knows an entry that its coder wrote in a register iff it has the same one,
or if it has one that counts over it (§5.2) and its `copies` say that it has what was done at that
time in that copy. A copy of the project knows an entry of coder *C* iff the document of *C* in it
does. What nobody wrote is known everywhere.

**Shared registers.** For each, let *m* be the winner in *X*'s copy and *o* the one in the other
copy, each read with the locks of its own copy (§5.9). Let *b* be the latest one, of any coder, that
both copies know. Where there is none, its default takes its place. If *m* and *o* have different
values, *o* is

1. nothing new, if *X*'s copy knows it;
2. otherwise a change, if the other copy knows *m*;
3. otherwise nothing new if its value is that of *b*, as then only *X*'s copy changed it, and *m* is
   to stay; a change if *m*'s value is that of *b*; and a conflict if neither is.

The setup is compared part by part in this way. What `codes.names` says follows from renaming codes,
so nobody decides about it. If *o* is a change, its names take the place of those in *m*; if it is a
conflict, both count, and where they give one name to different codes, those of the later setup do.
In either case, *X* keeps what *m* says of a name if the code it has in *o*, or what that code is
called there, is left out.

**Units.** What a unit is in a copy (§5.11) follows from its winning `rows` register and from the
batches that have the unit. A copy knows what the other says of a unit if it knows that register
and has those batches. If the unit is not the same in both, it is as above: nothing new, a change or
a conflict.

**Personal registers** of another coder are as in the joined document. Of *X*'s own, two different
values are nothing new if *X*'s copy knows the other one, a change if the other copy knows the one
in *X*'s, and a conflict if neither knows the other. (If somebody else took in both before, the
later one counts there, and comes back to *X* as a change.)

**What is written.** *X*'s decisions say which value a register is to have. It is written only where
the joined documents would give another one, so taking in changes without a conflict writes nothing
but what *X* learned by it (§5.13). A `codes.codebook` that is absent and one that names the first
codebook are the same.

- What stays as it was gets the value of *m*, or the default.
- A new node or codebook that is left out gets `deleted: true`; a new batch `false`; a unit the
  version that it had, and whether it counted.
- Work that is left out gets a `left_out` register with the latest stamp of what is there. If that
  would leave out too much of *X*'s own codes and flag on a unit, they are written anew instead.
- **Moves.** A node that both copies show in the same place was not moved, even if its `parent`
  names another group, as after a merge of groups. If moves or merges that are taken in close a
  cycle that neither copy had, the link that §5.4 cancels is taken back, so that it stays the same
  one whatever is written later.
- **Order.** The order of a group is compared by the nodes that both copies show in it.
  `children` or `root_children` are written only if another order would come out than the one it is
  to have.
- **The same node made twice.** Of the two, the one with the larger id gets `merged_into` with the
  other. That one gets the name, color, parent and place of *X*'s and the description that *X*
  chose. So two people who each find the same pair write the same link.
- **Locked codebooks.** Nothing in a locked codebook is later than its lock. If the codebook is to
  be locked, and something in either document was written after the lock, or is written now, then
  `locked: true` is written again. With the same stamp, every register that would count differently
  if there were no lock gets the value it is to have. So nothing that was left out comes back when
  the codebook is unlocked.
- **Deleted codebooks.** In a codebook that comes out deleted, a conflict need not be decided: what
  *m* says stays. The exception is a conflict about whether it is locked, as that decides which
  changes are still there when the codebook is restored. If *X* codes with it only in *t*, *X* does
  so here, too, if it is deleted in *t* already, and otherwise goes on with the codebook of *m*.

---

## 6. Writing files

An app instance acting as coder *X*

1. changes only `coders/X.json`. When *X* adds rows, it also makes a new file in `data/`. It never
   changes or deletes a data file or `project.json`;
2. takes in another copy of the project as §5.14 says. What it then writes to somebody else's file
   is only what that person's app wrote;
3. writes a file whole, in canonical form, replacing the old one only once all of it is
   written;
4. writes nothing before *X* was chosen, and never writes to a project that could not be
   opened.

---

## 7. Codebook file

For carrying a codebook into another project. Produced by export, consumed by import.

```json
{
  "format": "annotation-station/codebook",
  "version": "1.0",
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

---

## 8. Exports

All CSV exports are UTF-8 **with** BOM (so Excel detects the encoding), RFC 4180 quoting,
`\r\n` line endings, header row first. Undefined numbers are empty cells.

### 8.1 `codes.csv` (long format)

One row per applied code, for every coder and for the consensus layer. A unit on which nothing
applies has one row, with an empty `code`; a unit nobody coded has none.

| Column | Content |
|---|---|
| `unit_id` | Unit id |
| `coder` | Coder id, or `consensus` |
| `code` | Code name (after merges are resolved); empty if nothing applies |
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
| `kind`, `name`, `group_path` | The node. The last row has the kind `nothing` and no name: the units on which nothing applies |
| `source` | Coder id, or `consensus` |
| `scope` | As in `agreement.csv` |
| `units_in_scope`, `units_coded` | Units in scope, and how many of them the source coded (what the percentages on screen are of) |
| `total` | Units in scope carrying the code (for a group: any code beneath it) |
| `<field>=<value>`, one column per value of the chosen field | The same count restricted to units with that value; the column of units without a value is `<field>=` |

---

## 9. Project bundle (`.zip`)

A bundle is a zip of a project's files: the way to keep a project and to pass it on.

```
project.json
data/<batch-id>.json          one per batch
coders/<coder-id>.json        one per coder, canonical, already joined
export.json                   who made the bundle, and when
```

`export.json` is not part of the project. It is about this one copy, so that whoever gets it can be
told whose it is and how old:

```json
{
  "format": "annotation-station/export",
  "version": "1.0",
  "project": "p_4f8k2m9x1q",
  "by": "alex-7f3a",
  "exported": 1796401400000,
  "app": "1.0.0"
}
```

`project` is that of `project.json`, and `exported` is in ms since the Unix epoch, by the clock of the
computer. `by` is absent if the bundle was made without opening the project, and the whole file if it
was zipped by hand. Nothing in the project depends on what it says.

The app names a bundle `<project>-<coder>-<day>.zip`: the two names in lowercase letters, digits and
hyphens, and the day where it was made, as `YYYY-MM-DD`. Without `by` it is `<project>-<day>.zip`.

Reading a bundle accepts **only** these paths (anything else is an error), applies the
limits of §1.6 to the uncompressed sizes, and validates every file. Links, encrypted entries and
repeated names are errors too. One invalid file refuses the whole bundle. If `project.json` is from a
newer version, that is the reason given, also when there are other paths.

So that a project folder zipped by hand opens too, reading one

- looks for the files in one folder at the top of the archive if `project.json` is not at the top
  itself; everything then has to be in that folder. It can have any name, in any encoding, but it
  has to be a name: not empty, not `..`, and without `\` and control characters. What some programs
  write before every path, `./`, is fine;
- passes over entries for that folder, `data/` and `coders/`;
- passes over what operating systems add, without reading it: `__MACOSX/…`, and `.DS_Store`,
  `Thumbs.db` and `desktop.ini` anywhere.

The app never writes any of these.

Writing a bundle takes every file as it is now, including changes not yet saved.

---

## 10. Versioning and reserved extensions

- The current version of every format (§1.2), `"1.0"`, is everything above. When versions
  change, and what a new one may change, is in `VERSIONING.md`.
- **Span coding** is reserved as a later version of the coder format: one additional top-level
  member

  ```json
  "spans": { "s_…": {"t": 0, "v": {"unit": "…", "field": "…", "start": 0, "end": 0, "code": "c_…"} } }
  ```

  with `null` values meaning deleted. Three guarantees of today's versions make this possible and must not be
  broken: unit ids and field names are stable; unit text is never transformed after
  import; the shape of whole-unit `codes` never changes.
- **Encryption** of project files is not part of any version yet. If added it will be a
  new `format` tag wrapping these documents, not a change to them.
