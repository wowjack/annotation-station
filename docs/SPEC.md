# Functional specification — version 1

> **Status:** everything here is implemented (version 1.0.0). `TESTING.md` lists the tests
> behind each acceptance criterion. Two things only a person can check are still open: §11 in
> Safari itself, and the app on real disks (`TESTING.md`, "Manual checks").
> This document says what the product does. How it is built is in the architecture
> documents; what is on disk is in [`FORMATS.md`](FORMATS.md).

Each section ends with **acceptance criteria (AC)**: statements that must be
demonstrably true for the feature to count as done.

## 1. Scope and glossary

### 1.1 What version 1 is for

A small team (2–5 people) codes up to about 5 000 units of text or source code. Each
person applies any number of codes from one shared, evolving codebook to whole units.
The team can compare their codings, record a consensus, measure agreement and export the
results.

### 1.2 Glossary

| Term | Meaning |
|---|---|
| **Project** | A folder holding one imported dataset and everything the team does with it. |
| **Unit** | One codable item, e.g. one participant's answer to one question, or one code snapshot. Has an id and named fields. |
| **Field** | A named text value on a unit (`participant`, `question`, `response`, …). All fields are text. |
| **Importer** | A module that turns source files plus a few options into units. |
| **Codebook** | The project's tree of groups and codes. One per project; applies to every unit. |
| **Group** | A node of the codebook that organizes other nodes. Has a name, description and color. Cannot be applied to units. |
| **Code** | A leaf of the codebook that can be applied to units. Has a name, description and color. |
| **Coder** | A person working in the project. Identity is self-declared. |
| **Coding** | The set of codes one coder has applied to one unit. |
| **Coded** | A coder has coded a unit when their coding of it contains at least one code. |
| **Note**, **discuss flag** | A free-text remark and an on/off marker a coder can put on a unit. |
| **Consensus** | A team-agreed set of codes for a unit, kept separately from every coder's own coding. |
| **View** | Saved settings for walking through units: filters, grouping, order, layout, and which fields to show with which renderer. Shared by the team. |
| **Layout** | How a view presents units: `focus` (one at a time), `list` (cards) or `table` (rows). |
| **Renderer** | A module that draws one field of one unit (`text`, `code`, `diff-prev`). |
| **Scope** | A set of units an analysis runs on: all units, the units of a view, or a selection. |

## 2. Importing data

### 2.1 New-project wizard

1. **Destination.** Pick an empty folder (folder mode), or nothing (Firefox/Safari mode,
   §11). A folder that already contains `project.json` is refused with an offer to open
   it instead; one that already has files in `data/` or `coders/` is refused too. Other
   files in the folder are left alone.
2. **Source file.** Choose one file (`.csv`, `.tsv`, `.xlsx`). Each version 1 importer
   reads exactly one file.
3. **Importer.** Choose from the importers that accept that file type. Each shows a
   one-sentence description.
4. **Options.** A form generated from the importer. It updates as choices are made
   (choosing a sheet determines the column choices).
5. **Preview.** The first 20 units as they will appear, the total count, the field list,
   how many rows were skipped and why, and any warnings.
6. **What to look at.** Which fields are shown and how, which ones group the units and
   which put them in order: one or more views (§6), described with the controls of the view
   editor except filters. It starts with the default view (§6.6). The views become part of
   the project itself, not of anyone's work; the first one is where everybody starts. If a
   change above gives the data other fields, this step starts over.
7. **Name and create.** Enter a project name, then your own name. The project files are
   written and the project opens.

Import happens once. Version 1 has no re-import: a newer source file means a new
project (the codebook can be carried over, §10).

### 2.2 Common rules for table importers

- Accepted: `.csv` (comma), `.tsv` (tab), `.xlsx`. CSV/TSV must be UTF-8 (a leading
  byte-order mark is ignored); values may be quoted as spreadsheet programs write them
  (`"a, b"`, `""` for a quote, line breaks inside quotes), in TSV as in CSV.
- **Rows are numbered as a spreadsheet numbers them**: in a CSV file a blank line is a
  row, and a quoted value spanning several lines is part of one row. Row options, row
  ids and messages use these numbers.
- All values become text. Spreadsheet numbers appear in their shortest exact form (`0.1`,
  `42`, never an exponent); booleans as `true`/`false`; formulas as their last computed
  value; a cell holding an error (`#DIV/0!`) as empty, with a warning. Dates and times
  are ISO 8601: `2026-03-01`, `2026-03-01T14:30:00`, a time of day alone as `14:30:00`,
  a duration as hours `36:15:00`; milliseconds are added only when not zero (`.250`). A
  date-time at exactly midnight therefore appears as a date.
- **A cell is empty when it holds nothing or only whitespace.** This applies to empty
  rows, empty answers (`wide-table`) and empty ids.
- The header row supplies field names, without surrounding whitespace. An empty header
  cell becomes `column_<n>` (`n` is the column's position, counting from 1); a repeated
  header gets the first free suffix `_2`, `_3`, … and a warning in the preview. Every
  column up to the last one holding anything is a field, even if it is empty.
- Completely empty rows are skipped and counted.
- **Unit ids** come from the id columns chosen in the options, joined with `|` in the
  order chosen. If none are chosen the id is `r<row number>`. A row whose id cells are
  all empty stops the import. Ids must be unique: duplicates stop the import and the
  first few are listed with their rows. An id is at most 500 bytes, without control
  characters.
- An import that produces no units stops with that reason.
- Field values are stored exactly as read (whitespace included) and never altered
  afterwards.
- Text options (such as the sheet field name) lose surrounding whitespace.

### 2.3 `long-table` — one row per unit

For data that already has one response (or one code snapshot) per row.

| Option | Type | Notes |
|---|---|---|
| Sheet | choice | `.xlsx` only |
| Header row | number, default 1 | |
| ID columns | multi-choice, optional | |

Result: one unit per data row; every column is a field.

### 2.4 `wide-table` — one row per participant, one column per question

For survey-platform exports.

| Option | Type | Notes |
|---|---|---|
| Sheet | choice | `.xlsx` only |
| Header row | number, default 1 | |
| Label row | number, optional | A row holding each question's full text |
| First data row | number, default: the row after the header and label rows | Lets extra header rows be skipped |
| ID columns | multi-choice, optional | |
| Question columns | multi-choice, required | The columns to turn into units |
| Skip empty answers | flag, default on | |

Result: one unit per (row, question column), row by row and, within a row, in column
order. Its fields are every non-question column (carried unchanged, in column order),
plus `question` (the column's header), `question_label` (if a label row was given) and
`response` (the cell). Its id is the row's id, `|`, the question column's header. A
source column already named `question`, `question_label` or `response` stops the import
with a request to rename it. A column cannot be both an id column and a question
column; the label row cannot be the header row; the first data row must come after
both. The preview counts skipped empty rows and skipped empty answers separately.

### 2.5 `sheet-per-group` — one sheet per participant

For workbooks where each sheet holds one participant's rows.

| Option | Type | Notes |
|---|---|---|
| Sheets | multi-choice, default all | |
| Name of the sheet field | text, default `participant` | |
| Header row | number, default 1 | |
| ID columns | multi-choice, optional | |

Result: one unit per data row of every chosen sheet, sheets in workbook order; fields
are the sheet name (under the chosen field name) plus every column, in the first chosen
sheet's column order. Ids are the sheet name, `|`, the row's id. All chosen sheets must
have the same set of column headers, in any order; otherwise the import stops and names
the sheet and the differing columns. The sheet field name cannot be a column's name.
Only `.xlsx` files are accepted.

### 2.6 AC

- Each importer turns its fixture files into exactly the expected units.
- Every stop condition above produces a message naming the file, sheet, row or column
  involved; nothing is imported partially.
- A source file over 50 MB or producing over 20 000 units is refused with that reason,
  as is one exceeding the other import limits of `FORMATS.md` §1.6.
- The created `project.json` records importer, options and source file names.

## 3. Opening a project and working together

### 3.1 Opening

- **Folder mode** (Chrome, Edge): "Open project folder" shows the system folder picker;
  recent projects reopen with one click (the browser may ask to re-confirm access).
- A folder without a valid `project.json` and `data/units.json` is refused with the
  reason.

### 3.2 Identity

- Every time a project opens, the app asks **who you are**: pick an existing coder or
  enter a name to join as a new one. The coder last used in this browser is preselected.
- Your name is always visible in the top bar, with **Switch coder**.
- The same coder cannot have the project open in two tabs of one browser.
- Identity is not authenticated. Anyone with access to the folder can choose any coder.

### 3.3 Saving

- There is no save button. Changes are written to your coder file about two seconds
  after you stop making them.
- The top bar shows **Saved**, **Saving…**, **Unsaved changes**, **Not saved** or
  **Saving blocked**. Closing the tab with unsaved changes asks for confirmation.

### 3.4 Seeing each other's work

- The app re-reads the folder every few seconds and when the tab regains focus. New
  codes, renames, views, codings and consensus entries from other coders appear without
  any action.
- It does not matter how a coder file reaches the folder: a sync client, a network
  share, or copying the file by hand into `coders/`.
- Other coders' codings, notes and flags are always visible.
- When two people change the same thing at once, the later change wins. Contradictions
  that cannot both hold (two groups moved into each other; a code merged both ways) are
  resolved automatically and marked in the codebook so someone can tidy up.

### 3.5 Problems are shown, not hidden

- A coder file that cannot be read keeps its last good state in use and raises a banner
  naming the file.
- If **your own** file cannot be read, or was written by a newer version of the app,
  saving stops and a blocking banner explains what to do. The file is not overwritten.
- **Project info** lists every file found in `coders/`, whose it is, its status, and any
  redundant copies that are safe to delete by hand.

### 3.6 AC

- Two coders working on one folder each see the other's codebook edits and codings
  within 10 seconds, with no conflict files created by the app.
- Copying a coder file into `coders/` by hand has the same effect.
- With the app closed, every project file is readable JSON.
- A truncated teammate file raises a banner and leaves their previous codings visible;
  a truncated own file blocks saving and its bytes remain unchanged.
- The app never modifies or deletes any file other than the current coder's.

## 4. Workspace

The workspace has a top bar (project, view picker, search, coder, save status, menu),
the unit area, and the codebook panel (§5) on the right. Panels are resizable.

### 4.1 Layouts

| Layout | Shows | Typical use |
|---|---|---|
| `focus` | One unit at a time, large, with its position ("37 of 412") and group | Careful coding, keyboard-driven |
| `list` | A page of unit cards | Several responses at once |
| `table` | A page of rows, one column per shown field plus codes and note columns | Spreadsheet-like overview and bulk work |

Group headings separate groups in `list` and `table`. Pages have previous/next controls
and a page indicator.

### 4.2 What a unit shows

- The view's fields, in order, each drawn by its renderer.
- **My codes** as colored chips, each removable; a "+" opens the code picker.
- **Each other coder's codes** as chips labeled with the coder's name (read-only).
- **Consensus**, if set, as a distinct row of chips (read-only here; edited in Compare or in
  the side-by-side codebook, §5.6).
- **My note** (editable) and other coders' notes.
- **My discuss flag** (toggle) and an indicator of who else flagged the unit.

### 4.3 Applying codes

- Clicking a code in the codebook panel toggles it on the **target**: the current unit
  in `focus`; in `list` and `table`, the selected units if any, otherwise the active
  unit (the one last clicked or moved to).
- The **code picker** (`c`) is a searchable list of codes; Enter toggles the highlighted
  code and the picker stays open for more.
- Any number of codes can be on a unit. Removing the last one makes the unit uncoded.

### 4.4 Bulk apply

- In `list` and `table`, units have checkboxes. Shift-click selects a range; "Select all
  N in this view" selects across pages.
- With a selection, each code in the panel shows whether all, some or none of the
  selected units carry it. Clicking a code adds it to all selected units, or, if all
  already have it, removes it from all.
- The action is one step: it is saved together or not at all.

### 4.5 Search

- The search box narrows the current view to units containing the text in any field
  (literal, case-insensitive) and shows the match count.
- The `text` renderer highlights the matches. (Code renderers do not, in version 1.)

### 4.6 Keyboard

| Key | Action |
|---|---|
| `→` / `j`, `←` / `k` | Next / previous unit (`focus`); next / previous page otherwise |
| `↓`, `↑` | Next / previous active unit (`list`, `table`) |
| `x` | Select / deselect the active unit |
| `c` | Open the code picker |
| `n` | Edit my note |
| `d` | Toggle my discuss flag |
| `/` | Focus the search box |
| `Esc` | Close picker or dialog; clear search |

Keys act only when focus is not in a text field. There are no per-code hotkeys in
version 1.

### 4.7 AC

- A unit can be coded, uncoded, annotated and flagged using the keyboard alone.
- Applying a code to 200 selected units results in one save and all 200 codings.
- Other coders' chips update within a cycle of their file changing.
- The last view and position are restored when the project is reopened in the same
  browser.

### 4.8 Group pickers

In a grouped view, a picker above the units for each field it groups by narrows the view to
one value of that field; "All" widens it again. With a view grouped by task and then
participant, the same two pickers give three walks: a task's participants, a participant's
tasks, and one participant's submissions for one task.

- Each picker has buttons for the previous and the next value. It offers only values that
  still have units under the search and the other pickers, with how many.
- Picking stays on the current unit if it is still shown, and starts from the first one
  otherwise.
- Choices are the coder's own, like the search: they are not saved in the view or anywhere
  else, and carry over to another view that groups by the same field.
- Where "the current view" is a scope (Compare, Agreement, Summary), it means the view as
  narrowed, and the screen and the CSV say so.

AC: the three walks above show exactly the expected units in order; a coder's choice changes
neither the shared view nor what others see.

## 5. Codebook

### 5.1 Structure

- A tree of groups and codes, any depth. Groups contain groups and codes; codes are
  leaves. Only codes are applied to units.
- Each node has a name (required, need not be unique), a description, and a color.
- A node without its own color uses its parent's. New top-level nodes get the next
  unused color from a 12-color palette; any color can be chosen, or "inherit".
- Two live nodes with the same name are both marked as duplicates.

### 5.2 Editing

Everyone can edit the codebook at any time.

| Action | How | Effect |
|---|---|---|
| Add group / code | "+" on a group or at top level; type a name | Appended at the end of that parent |
| Rename, describe, recolor | Inline / side sheet | |
| Move, reorder | Drag: onto a group = into it (at the end); between nodes = that position | Works across groups |
| Delete | Menu; confirmation states how many codes are beneath and how many codings will be hidden, across all coders | The node and everything beneath it disappear from the tree and from every coding |
| Restore | From the **Deleted / merged** list, which shows each deletion with who and when | Everything deleted in that action returns, codings included |
| Merge code into… | Menu → choose target; confirmation states how many codings will count as the target | The source disappears; all its codings, by every coder, count as the target |
| Unmerge | From the **Deleted / merged** list | The source returns with its codings |
| Import codebook | Menu → choose a codebook file | Its nodes are added at top level as new nodes |

- A code cannot be turned into a group. To subdivide a code, create a group, move the
  code into it and add siblings.
- A group cannot be moved into itself or anything beneath it.
- There is no undo. Toggling a code again reverses a toggle; Restore and Unmerge reverse
  deletions and merges.

### 5.3 What others' concurrent edits look like

- A code someone adds under a group you are deleting at the same time is not deleted; it
  appears under the nearest remaining parent.
- A node whose move was cancelled to break a cycle appears at top level with a marker
  explaining why. Moving it anywhere clears the marker.
- A code used in codings but defined in no available coder file shows as
  "(unknown code)" with a marker. This happens when a coder file is missing.

### 5.4 What the panel shows

- **What is on the current unit.** A code's row is filled with the code's color: solid if
  the current coder applied it, pale if only others did. Solid rows also have a check mark,
  and rows that others applied say by whom, so color is never the only cue. With several
  units selected only the current coder's codes are shown (§4.4).
- **What a code means.** Pointing at a code or group that has a description, or reaching it
  with the keyboard, shows the description beside the panel. `Esc` hides it.
- **Counts.** Each code shows how many units carry it for the current coder and, on hover,
  per coder. Groups show the number of units carrying any code beneath them.

### 5.5 AC

- Every action in §5.2 works by mouse and has a keyboard-reachable equivalent.
- Deleting a group with codings and restoring it returns the tree and every coder's
  codings exactly.
- After merging A into B, every view, count, agreement figure and export treats A's
  codings as B's; after unmerging, as A's again.
- Two coders adding codes to the same group at the same time both keep their codes.
- The concurrent cases in `FORMATS.md` §5.8 behave as stated there.

### 5.6 Side by side

**Side by side** gives the codebook a column for every coder, the current one first, next to
each code, for the current unit. It is on by default when the project has more than one
coder; the choice is the coder's own and remembered in this browser.

- A coder's cell is filled if they applied the code, in the colors of §5.4.
- **Agree** says how many of the coders *who coded the unit* applied the code ("2/3"), marked
  where they differ. It is empty for codes nobody applied, and while fewer than two have
  coded the unit. A line above counts the codes agreed and differed on.
- **Consensus** is edited here: clicking a cell puts the code in or takes it out, **Use** under
  a coder's name takes over their codes, **Clear** removes it. The rules of §7.2 hold.
- The list can be limited to the codes on the unit, or to those where coders differ.

AC: the cells, the agreement and the consensus match the coder files; changing the consensus
changes nobody's own codes.

## 6. Views

A view answers "which units, in what order, shown how?". Views are shared: every coder
sees the same list and may edit any of them. The view you are on and your position in it
are yours alone.

A project comes with the views described when it was created (§2.1 step 6): they are in
`project.json` and say what matters in the data. They are listed first, in that order. Views
made later, and changes to the project's own ones, are part of the work of whoever saves
them, like codebook edits: they count for everyone, and `project.json` stays as it was.

### 6.1 Definition

```ts
type ViewDef = {
  name: string;                         // 1–80 characters
  filters: Filter[];                    // a unit must match all of them
  group_by: string | string[] | null;   // a field, or 2–5 different fields, outermost first
  order:
    | { kind: "source" }                // the order of the imported data
    | { kind: "sorted"; keys: { field: string; descending: boolean }[] }  // 1–5 keys
    | { kind: "shuffled"; seed: number };                                  // 0 … 4294967295
  layout: "focus" | "list" | "table";
  page_size: number;                    // 10–500; used by list and table
  fields: { field: string; renderer: string; options: Record<string, OptionValue> }[];  // at least one
};
```

### 6.2 Filters

```ts
type Filter =
  | { kind: "field_is";     field: string; values: string[] }
  | { kind: "text";         query: string }
  | { kind: "coded";        by: CoderRef; coded: boolean }
  | { kind: "has_code";     code: string; by: CoderRef | "anyone" | "consensus" }
  | { kind: "discuss";      by: CoderRef | "anyone" }
  | { kind: "disagreement" }
  | { kind: "no_consensus" };

type CoderRef = "me" | string;          // "me" = whoever is using the view
```

| Filter | A unit matches when |
|---|---|
| `field_is` | the field's value equals one of the values exactly |
| `text` | any field contains the query (literal, case-insensitive) |
| `coded` | the coder has / has not coded it |
| `has_code` | the code is in that coder's coding (`anyone`: in any coder's; `consensus`: in the consensus). A merged code stands for its target |
| `discuss` | that coder (or anyone) flagged it |
| `disagreement` | at least two coders have coded it and their codings are not all identical |
| `no_consensus` | it has no consensus |

Because of `me`, one shared view "Uncoded by me" works for everybody. A filter that
names a deleted code or an unknown coder matches nothing and is marked in the editor.

### 6.3 Grouping and order

- `group_by` puts units with the same value of one field together. Groups appear in
  natural order of that value ("P2" before "P10"), empty values last. With several fields
  there are groups within groups: a group is then the units that share all their values.
- Within a group (or overall, without grouping) the order is `source`, `sorted` by up to
  five fields in natural order, or `shuffled`.
- `shuffled` is a repeatable random order determined by the seed: the same for every
  coder, every time. "Reshuffle" picks a new seed.

These combine to cover the common walks: *every answer to one question, then the next
question* is `group_by: question`; *everything from one participant, then the next* is
`group_by: participant`; *code snapshots in time order per student* is
`group_by: student`, `sorted` by timestamp; and *each participant's submissions, task by task*
is `group_by: [task, participant]`, `sorted` by submission number.

### 6.4 Renderers

Each shown field names a renderer.

| Renderer | Options | Shows |
|---|---|---|
| `text` | — | The text, line breaks preserved, search matches highlighted |
| `code` | language | Source code with syntax colors and line numbers |
| `diff-prev` | language | What changed in this field compared with the **previous unit in the same group**, as a line diff; the first unit of a group is shown whole |

`diff-prev` is why grouping and order matter for code data: with `group_by: student` and
order by timestamp, each snapshot shows the student's changes since their last one. A
field may be shown twice, e.g. once as `code` and once as `diff-prev`.

### 6.5 View editor

A side sheet with a live preview of the first page: name, filters (add/remove),
group-by, order, layout, page size, and the field list (add, remove, reorder, choose
renderer and its options). Saving a view changes it for everyone; "Save as new" makes a
copy; deleting asks for confirmation.

### 6.6 Default view

The wizard starts from one view, **All units**: no filters, no grouping, source order,
`table` layout, page size 50, every field with the `text` renderer. A project without any
view shows its units this way too.

### 6.7 AC

- The three walks in §6.3 can be built in the editor without writing anything by hand.
- Views described in the wizard are in `project.json` and in no coder file; a new coder
  starts with the first one. Changing one in the app leaves `project.json` as it was and
  counts for everyone.
- A view saved by one coder appears for another within 10 seconds.
- A shuffled view shows the same order to two coders and after reopening.
- A view naming a renderer this build does not know still opens, drawn as text with a
  marker.
- `diff-prev` on the snapshot fixture shows exactly the expected added and removed
  lines.

## 7. Compare and consensus

### 7.1 Compare

A table of units for a scope (all units, the current view, or the current selection):
the unit's fields (per the current view), one column per coder with their coding, and
the consensus column. Rows where coders differ are marked. Show: **all**,
**disagreements** (as defined by the `disagreement` filter), or **unresolved** (no
consensus).

### 7.2 Consensus

- The consensus for a unit is one set of codes, shared by the team and editable by
  anyone. It never changes anybody's own coding.
- Per row: **Use Alex's** copies a coder's coding into the consensus; the consensus cell
  can also be edited directly with the code picker; clearing it removes the consensus.
- The same can be done while reading a unit, code by code, in the side-by-side codebook
  (§5.6).
- **Accept unanimous** sets the consensus for every unit in scope that at least two
  coders have coded, all of them identically: a unit on which two coders agree and a
  third differs is not unanimous. It says beforehand how many units it will set and how
  many of those have a different consensus that it replaces, and afterwards how many it
  set.
- Each consensus entry shows who set it and when.
- If two people set the consensus for the same unit at once, the later set wins as a
  whole; sets are never blended.

### 7.3 AC

- Setting, changing and clearing consensus leaves every coder's own codings unchanged.
- "Accept unanimous" sets exactly the units meeting its rule and no others.
- Consensus appears in views (`has_code … consensus`, `no_consensus`), summaries and
  exports.

## 8. Agreement

A tool the team runs whenever it wants; nothing is stored.

### 8.1 Inputs

- **Scope**: all units, the current view (including an active search), or the current
  selection.
- **Coders**: any two or more; default is everyone who has coded at least one unit in
  scope.

### 8.2 What is compared

For each code, each coder's judgement on a unit is *present*, *absent*, or *missing*:

- present: the code is in their coding of the unit;
- absent: they coded the unit, without this code;
- missing: they have not coded the unit at all.

A unit that only one of the compared coders has coded cannot be compared and is left
out. Because "coded" means "has at least one code", a coder who thinks nothing applies
must say so with an explicit code (for example "None") for that judgement to count.

### 8.3 Output

- Header: units in scope; units left out because only one compared coder coded them;
  units nobody coded.
- One row per code: percent agreement, Cohen's κ (mean over coder pairs, with the
  per-pair values on demand), Fleiss' κ, Krippendorff's α, each with the number of
  units or comparisons it rests on.
- Overall rows: mean, minimum and maximum of each statistic across codes, and the share
  of comparisons where two coders' whole codings are identical.
- A statistic that cannot be computed (for example, κ and α of a code nobody used in
  scope) shows "n/a" with the reason, never a number. Percent agreement of such a code
  can be computed: it is 100%, because everyone judged it absent.
- Export as CSV.

Definitions and formulas: `crates/core/ARCHITECTURE.md` §9. Agreement is computed for
codes only, not for groups.

Because coders can always see each other's codes, these figures describe agreement
between codings that were not necessarily made independently.

### 8.4 AC

- The published reference examples produce the published values.
- Changing scope or coders changes the counts in the header consistently with the rows.
- Merged codes are counted as their targets; deleted codes are ignored.
- The exported CSV contains exactly the numbers shown.

## 9. Summaries

- Choose a **source** (one coder, or the consensus), a **scope**, and optionally a
  **field** to break down by.
- A table in codebook order, indented by depth: for each code, the number of units in
  scope carrying it; for each group, the number carrying any code beneath it (a unit
  counts once). With a field chosen, one column per value of that field.
- Percentages are of the units in scope that the source has coded; that number is shown.
- A field with more than 50 distinct values is refused for the breakdown.
- Export as CSV.

**AC**: counts equal a manual count on the fixture project; group totals never exceed
the number of coded units; the CSV equals the table.

## 10. Exports and codebook import

| Export | Content |
|---|---|
| Codes (CSV) | One row per applied code: `unit_id, coder, code, group_path`, for every coder and the consensus (coder `consensus`) |
| Workbook (XLSX) | Sheet `codes`: the same rows. Sheet `codebook`: every group and code with its path, description and color |
| Codebook file | The codebook's structure, names, descriptions and colors, for importing into another project |
| Project bundle (ZIP) | The whole project folder, for backup or handing over |
| Agreement, Summary (CSV) | From their own screens |

- Exports contain what is currently effective: merges applied, deleted codes left out.
  The bundle instead holds the coders' files themselves, with everything in them.
- A file in `coders/` that cannot be read is missing from every export, except for the
  last version that could be read; the Export dialog names such files.
- Exports are ordinary files the user chooses to create; the app does not track them.
- Importing a codebook file adds its nodes as new top-level nodes; nothing is matched by
  name, so importing into a non-empty codebook can create duplicates (which are marked).

Exact columns and file layouts: `FORMATS.md` §7–§9.

**AC**: each export of the fixture project equals its golden file; exporting a codebook
and importing it into a new project reproduces the tree, names, descriptions and colors;
no cell of the workbook is a formula.

## 11. Firefox/Safari mode

Firefox and Safari cannot open a folder in place. In those browsers:

- The project is kept in a private working copy inside the browser.
- **Open**: choose the project folder (it is read, not modified) or a project bundle.
  Opening again later brings in other coders' newer files; nothing already in the
  working copy is ever lost by doing so.
- **Share your work**: "Download my coder file", then put that file into the project's
  `coders/` folder. "Download project" gives a bundle of everything.
- A banner always states that your work is stored in this browser until you download
  it, and whether there are changes since your last download. Closing the tab with
  undownloaded changes asks for confirmation.
- **Safari may delete a site's stored data after seven days without use.** In Safari the
  banner says so. Download your coder file at the end of every session.
- Creating a project works the same way and ends by offering the bundle.
- **Remove from this browser** deletes the working copy (after warning about
  undownloaded changes). Use it on computers that are not yours.

Everything else behaves as in folder mode.

**AC**: on Firefox and Safari engines, a project can be opened from a folder and from a
bundle, coded, and the downloaded coder file, placed in a folder-mode project, shows
those codings; re-importing an older copy of the folder loses nothing.

## 12. Not in version 1

Stated so that their absence is a decision, not an oversight.

- Coding spans of text inside a unit (the file format reserves room for it).
- Undo/redo; per-code keyboard shortcuts.
- Re-importing or updating a project's data; editing unit text.
- Several codebooks, or codes limited to certain questions.
- Blind coding; assignments; coding rounds; a done-marker.
- Agreement at group level; pooled κ; set-based α.
- Encryption or any app-level access control; authenticated identity.
- A desktop app; offline installation; mobile browsers.
- Importers for folders of files, non-UTF-8 CSV, images, audio or PDF.
- Machine-suggested codes.
