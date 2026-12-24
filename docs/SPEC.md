# Functional specification — version 1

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
| **Comment**, **flag** | A remark under a coder's name on a unit, which others can reply to, and an on/off marker a coder can put on a unit. |
| **Consensus** | A team-agreed set of codes for a unit, kept separately from every coder's own coding. |
| **Setup** | What the project says its data's columns are for: which ones group and order the units, which are shown and with which renderer, and which one holds codes. Shared by the team. |
| **Filter** | A condition on the units one coder looks at, for example "no codes from me". Personal and never saved. |
| **Layout** | How units are presented: `focus` (one at a time), `list` (cards) or `table` (rows). |
| **Renderer** | A module that draws one field of one unit (`text`, `code`, `diff-prev`). |
| **Scope** | A set of units an analysis runs on: all units, the units shown, or a selection. |

## 2. Importing data

### 2.1 New-project wizard

1. **Destination.** In the browser (§11; preselected, and the only choice in Firefox and
   Safari) or, in folder mode, an empty folder the user picks. A folder that already contains `project.json` is refused with an offer to open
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
6. **What the columns are for.** Which ones group the units, which put them in order, which
   are shown and how, and whether one holds codes: the setup (§6). It starts with the default
   (§6.6) and becomes part of the project itself, not of anyone's work. If a change above
   gives the data other fields, this step starts over.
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

- **Open project (.zip)**, in every browser, is the first way to open a project. The project is
  then kept **in the browser** (§11). If it is there already, the work in the file is joined
  into it. A project folder zipped by hand opens too, with a folder around the files and the
  files that operating systems add (`FORMATS.md` §9).
- **Open project folder**: in Chrome and Edge this is **folder mode**, where the app works in the
  folder itself. It suits a team with a synced folder, since everyone's work appears by itself.
  The browser may ask to re-confirm access. Firefox and Safari read the folder like a `.zip`.
- A file or folder without a valid `project.json` and `data/units.json` is refused with the
  reason.
- The home screen lists the projects in the browser and, in folder mode, the folders opened
  before. Each says how many of its units somebody has coded, in percent and as a number, the
  same for each coder by name, how many codes the codebook has, and when it was created and last
  saved here. These are read from the project each time and
  remembered nowhere; a folder the browser has to ask about first is listed without them.
- A project in the browser can be opened, downloaded as a `.zip` and removed there.

AC: a project sent back and forth as a `.zip` between two coders holds the work of both, also what
each did in the meantime; the figures on the home screen are those of the project; a project
that cannot be read is named as such and can be removed.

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
  codes, renames, setup changes, codings and consensus entries from other coders appear without
  any action.
- It does not matter how a coder file reaches the folder: a sync client, a network
  share, or copying the file by hand into `coders/`.
- Other coders' codings, comments and flags are always visible.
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

### 3.7 Merging two projects

**Merge two projects**, on the home screen, makes one project file out of two copies that were
coded apart, with everybody's work from both. Opening a file (§11) also adds its work, but there
the latest change wins (§3.4). Here nothing may win over anything: if one copy has something that
would come out different in the result, nothing is merged and every reason is listed.

- The two must be copies of one project, with the same name, origin and data. Two projects made
  separately are refused also if their data is the same: their codes are not the same codes.
- Refused: a code or group that is in both copies but has another name, description, color, group
  or state (deleted, merged); different uses of the columns or starting filters (§6.1); a different
  consensus for a unit; new codes, or new groups, that have the same name in both, since they would stay two.
- A coder can be in both copies if one copy has their earlier work; the later is taken and this is
  said. A coder who went on separately in both is refused.
- Refused too: a file that has nothing the other does not have, and any file the app cannot read in
  full.
- Codes, groups, comments, flags and consensus entries that only one copy has are no difference. Nor
  is the order of the codebook, which is only mentioned.
- The result is downloaded as a new file. The two files, and the projects in the browser, stay as
  they are.

AC: in the merged project each coder has exactly the codes, comments and flags they had, whichever
file was chosen first; every difference above is refused with its reason.

### 3.8 Projects from an earlier version

Annotation Station follows semantic versioning (`VERSIONING.md`). Every version opens projects made
by every earlier one; a project made by a **newer** version is refused with "reload the page".

- A project with a coder file from an earlier **major** version (for example 1.x, opened in 2.0)
  is converted when the app saves into it: in a project kept in the browser its coder files when
  it is opened, in a project folder only your own file. Before anything is written, the app keeps
  the files as they were in this browser. `project.json` and `data/units.json` are never
  rewritten, so a project whose coder files are all converted has nothing more to convert, also
  in another browser.
- Before you choose who you are, a notice says which version made the project and which this is,
  what each major version since then changed, and anything converting could not keep (such as the
  extra views of a version 1 project). **Open and convert** goes on; **Download the files as they
  were (.zip)** saves them; **Cancel** goes back without writing to a project folder. The notice
  comes once per project and major version in each browser. A project brought into the browser is
  converted as it comes in; after **Cancel**, the notice comes again when it is opened.
- **Project info** lists the files kept from earlier versions, to download as a `.zip` or delete.
  **Remove from this browser** deletes them with the project.
- Projects from an earlier minor version of the same major are converted without a word: such a
  conversion may not lose anything.

AC: a project made by version 1.x opens in 2.0 with the notice, and the downloaded files are byte for
byte the ones opened; after going on, every coding, comment, flag, consensus entry and codebook is
as before; a project folder is unchanged after Cancel; a project of this version, or one whose coder
files were all converted, opens without the notice; a file from version 99.0 is refused.

## 4. Workspace

The workspace has a top bar (project, coder, save status, export, menu), the unit area, and
the codebook panel (§5) on the right. Panels are resizable. Below both is the navigation bar:
going on by group and unit (§4.8), the search (§4.5), the filters (§4.9) and the layout.
Compare, Agreement and Summary keep the search and the filters of it.

### 4.1 Layouts

| Layout | Shows | Typical use |
|---|---|---|
| `focus` | One unit at a time, large, with its position ("37 of 412") and group | Careful coding, keyboard-driven |
| `list` | A page of unit cards | Several responses at once |
| `table` | A page of rows, one column per field shown in tables plus codes, consensus and comments columns | Spreadsheet-like overview and bulk work |

The project says which layout everybody starts with (§6.1), one at a time unless it says
otherwise; each coder can switch, and the browser remembers it.

Group headings separate groups in `list` and `table`. Pages have previous/next controls
and a page indicator. In `focus`, **Previous** and **Next** at the top left and top right of
the unit step to the previous and next unit, as `←` and `→` do; my flag is between them.

### 4.2 What a unit shows

- The fields the setup names, in order, each drawn by its renderer.
- Its codes are in the codebook (§5.4, §5.6), not again under the text: what I applied is
  filled in, and side by side every coder and the consensus have a column. In the table they
  are columns of their own.
- **My flag** (toggle, "Flag") and an indicator of who else flagged the unit. In `focus` it is
  at the top, between Previous and Next.
- **Comments**, at the bottom: everyone's, each under its author's name with when it was
  posted, and "(edited)" if it was changed since. A comment starts a thread, and its replies
  follow it, indented, in the order they were posted. Threads are one level deep: replying to
  a reply adds to the same thread. Each comment has **Reply**; my own have **Edit** and
  **Delete** too, which nobody else's have. A deleted comment that has replies stays, as
  "Deleted comment", so they keep their place; otherwise it is gone. Last is a box to write a
  new comment, posted with **Comment** or Ctrl+Enter. What I typed there and did not post
  stays while I look at other units, until the project is closed. In the table, the comments
  column counts them and opens them with the flag in a dialog.

**Code references.** Text can name a code as `[[name]]`, for example "I added
[[draws_on_c_cpp]] because…". Where the name is that of a live code of the codebook in use,
the reference is drawn as the code's chip, in its color, in the running text: in fields drawn
with `text` or `featured`, in comments, and under a comment while I write it. Spaces inside
the brackets are ignored. Anything else, such as a name that is no code (or no longer one,
after a rename), stays as it was typed, brackets included. References are only drawn: they are
stored, exported and searched as the text they are, and coding never changes them.

### 4.3 Applying codes

- Clicking a code in the codebook panel toggles it on the **target**: the current unit
  in `focus`; in `list` and `table`, the selected units if any, otherwise the active
  unit (the one last clicked or moved to).
- The **code picker** (`c`) is a searchable list of codes; Enter toggles the highlighted
  code and the picker stays open for more.
- Any number of codes can be on a unit. Removing the last one makes the unit uncoded.

### 4.4 Bulk apply

- In `list` and `table`, units have checkboxes. Shift-click selects a range; "Select all
  N shown" selects across pages.
- With a selection, each code in the panel shows whether all, some or none of the
  selected units carry it. Clicking a code adds it to all selected units, or, if all
  already have it, removes it from all.
- The action is one step: it is saved together or not at all.

### 4.5 Search

- The search box narrows the units shown to those containing the text in any field
  (literal, case-insensitive) and shows the match count.
- The `text` renderer highlights the matches. (Code renderers do not, in version 1.)

### 4.6 Keyboard

| Key | Action |
|---|---|
| `→` / `j`, `←` / `k` | Next / previous unit (`focus`); next / previous page otherwise |
| `↓`, `↑` | Next / previous active unit (`list`, `table`) |
| `]`, `[` | Next / previous value of the innermost grouping field (§4.8) |
| `}`, `{` | Next / previous value of the outermost grouping field |
| `u` | Next unit I have not coded |
| `x` | Select / deselect the active unit |
| `c` | Open the code picker |
| `n` | Write a comment |
| `f` | Toggle my flag |
| `/` | Focus the search box |
| `Esc` | Close picker or dialog; clear search |

Keys act only when focus is not in a text field. There are no per-code hotkeys in
version 1.

### 4.7 AC

- A unit can be coded, uncoded, annotated and flagged using the keyboard alone.
- Applying a code to 200 selected units results in one save and all 200 codings.
- Other coders' chips update within a cycle of their file changing.
- The last place, layout and order of the groups are restored when the project is reopened in the same
  browser.

### 4.8 Going from group to group

The navigation bar has a stepper for each field the setup groups by (§6.1), outermost first,
and one for the unit itself. Each shows the value one is at and its place ("2/3"), and has:

- **‹ and ›**: the previous and the next value. After the last participant of a task comes the
  first one of the next task. Going to another value of an outer field stays with the same
  inner one where it can: the next task, same participant.
- **A list** of the values beside it, opened by clicking the value, with how many units of
  each the coder has coded. Typing finds one; at most 200 are listed at a time.
- **Only** (not for units): stay within this value. ‹ and › of the other steppers then do not
  leave it; its own go to the next value and stay within that one.

With units grouped by task and then participant, this gives the walks through a task's
participants, a participant's tasks, and one participant's submissions for one task.

- The "⇄" between two steppers puts the second field before the first: person by person
  instead of task by task. The browser remembers this order for the coder.
- **Next uncoded** goes to the next unit the coder has not coded, from the start again after
  the last one. Beside it are the position among the units shown and how many are coded.
- In the list and table layouts the steppers move the active unit, and there are buttons for
  the pages.
- Filters and the search (§4.9, §4.5) decide what there is to go to.
- "Only" and "⇄" stay on the current unit if it is still shown, and start from the first one
  otherwise.
- These choices are the coder's own, like the search, and never saved to the project.
- Where "the units shown" are a scope (Compare, Agreement, Summary), they are those left by
  the groups one stays in, the filters and the search, and the screen and the CSV say so.
- If the setup groups by nothing, the bar offers to choose a column.

AC: the three walks above show exactly the expected units in order; each stepper, the lists
and the keys lead to the expected unit; a coder's choice changes neither the project nor what
others see.

### 4.9 Filters

The **Filter** button opens a menu with the coder's filters. A unit is shown if it matches all
of them. Each takes effect at once, and the menu says how many units are left.

| Button | Filter |
|---|---|
| No codes | Units with *no codes* / *any code* from me, another coder, anyone or the consensus |
| A specific code | Units that *have* / *do not have* a code, or any code of a group, from any of these |
| A column value | Units with one value of a field. A field with over 100 different values is for the search instead |
| Flagged | Units flagged by me, another coder or anyone |
| Disagreement | Units whose coders differ |
| No consensus | Units without a consensus |
| Another codebook | Units coded by me, another coder or anyone with another codebook than the one counted with (§5.7). Shown once there are several codebooks |

- Above the bar, each filter, and each group the coder stays in, is told in words, with a "×"
  to remove it. "Show all" removes them all, and the search.
- **A unit on the screen stays until the coder moves on**, even if it stops matching. Under
  "no codes", a second code can so be applied to the same unit, and going to the next unit
  skips none. Nothing but the coder's own moving changes which units are on the screen: not
  their own changes, whatever filters they started with, nor a teammate's changes to units
  before them, which only change the position shown.
- Everybody starts with the filters of the setup (§6.1), if it has any.
- Filters are the coder's own. They are saved nowhere, not even in the browser, because they
  can hold study data; they are gone when the project is closed. Only the setup's, which are
  part of the project, are saved: in the project.

AC: coding every unit under "no codes" visits each exactly once; filters by coder, code, group
and value show exactly the expected units; nothing of them is found in the project or the
browser's storage.

### 4.10 Settings

**Settings** (the gear, on the home screen and in the workspace) holds how the app looks. It is the
coder's own, remembered in this browser, and never part of a project.

- **Appearance**: light, dark, or as the system is set.
- **Theme**: four colors, from a list or any four one types or pastes, in any order. In the dark the
  darkest is the background and the lightest the text; in the light the reverse.
- **Accent**: one color for main buttons, focus, and what is pressed or checked; from a list or any.
- Text stays readable with any colors: one that would have too little contrast is adjusted.

AC: a choice shows at once, after a reload and in other tabs; every theme meets WCAG AA in the light
and the dark.

## 5. Codebook

### 5.1 Structure

- A tree of groups and codes, any depth. Groups contain groups and codes; codes are
  leaves. Only codes are applied to units.
- Each node has a name (required, need not be unique), a description, and a color.
- A node without its own color uses its parent's. New top-level nodes get the next
  unused color from a 12-color palette; any color can be chosen, or "inherit".
- Two live nodes with the same name are both marked as duplicates.

### 5.2 Editing

Everyone can edit a codebook at any time, unless it is locked (§5.7).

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
- After merging A into B, every filter, count, agreement figure and export treats A's
  codings as B's; after unmerging, as A's again.
- Two coders adding codes to the same group at the same time both keep their codes.
- The concurrent cases in `FORMATS.md` §5.8 behave as stated there.

### 5.6 Side by side

**Side by side** gives the codebook a thin column for every coder, the current one first, and
one for the consensus, for the current unit. It is on by default when the project has more than one coder; the choice is the
coder's own and remembered in this browser.

- In a coder's column is a circle in the code's color if they applied the code, and nothing
  otherwise. Their names stand upright above the columns.
- Agreement is in §8, and the consensus is made in Compare (§7).

AC: the circles match the coder files, and each is in its coder's column.

### 5.7 Codebooks

A project can have several named codebooks, for example one per round of coding. The first
is called "Codebook". The **Codebooks** screen lists them, with where each came from, who made
it and when, how many codes it has and who codes with it.

- **Making one.** A new codebook is empty or a copy of another one. A copy keeps the identity
  of every code, so "the same code" means the same thing in both and codings can move between
  them. What is deleted in the original is not copied.
- **Coding with one.** Everyone codes with one codebook and can switch on the Codebooks screen.
  The panel names it. Every coding remembers the codebook it was made with.
- **Switching.** A coding whose codes are all in the new codebook moves over, under their new
  names (renamed, moved or merged codes included). A coding with a code the new codebook
  deleted stays as it was and **waits for review**: the panel counts them, the filter "Another
  codebook" finds them, and on such a unit the panel lists what each code becomes. **Move**
  makes it a coding of the new codebook; codes that are not there are dropped then, and only
  then. Applying a code on such a unit moves it too. Nothing is dropped unseen.
- **Changing one that is not one's own.** **Edit** on the Codebooks screen shows another
  codebook in the panel to change it. Codes cannot be applied meanwhile.
- **Locking.** A locked codebook can be coded with and copied but not changed: the panel has no
  editing controls, and edits are refused. Anyone can unlock it; the screen shows who locked
  or unlocked it last, and when. Edits that arrive from someone who had not seen the lock yet
  do not count until it is unlocked.
- **What changed.** Two codebooks are compared code by code: added, deleted, merged, unmerged,
  renamed, described, recolored and moved. By default the newest one is compared with the one
  it was made from.
- **Merging.** Merging two codebooks makes a third; both stay as they are. What only one of
  them changed since they went apart is taken from it, additions included. Where both changed
  the same thing differently, or one deleted what the other changed, the reviewer chooses a
  side for each, or writes a name or description. The order of codes never conflicts: the
  first codebook's order is taken where both changed it.
- **Counting.** Compare, Agreement and Summary count with one codebook, one's own by default
  and another one if chosen there. Codings made with other codebooks are left out, and the
  screen says how many. Every other screen uses one's own codebook. Consensus belongs to a
  codebook.
- Codebooks cannot be deleted. A split code shows as the deletion of the old code.

AC: switching to a copy moves every coding; after a code is deleted in the new codebook, its
codings wait for review until moved; a locked codebook refuses edits; a merge of two copies has
both sides' changes and asks about each conflict (`e2e/test_codebooks.py`,
`crates/core/tests/codebooks.rs`).

## 6. What the columns are for

### 6.1 The setup

Each project has one **setup**. It describes the data, so everybody shares it; what a coder
does with it (picking groups, filtering, switching the layout) is theirs alone.

```ts
type Setup = {
  group_by: string[];                   // 0–5 different fields, outermost first
  order:
    | { kind: "source" }                // the order of the imported data
    | { kind: "sorted"; keys: { field: string; descending: boolean }[] }  // 1–5 keys
    | { kind: "shuffled"; seed: number };                                  // 0 … 4294967295
  show: {                               // at least one, and at least one with `table`
    field: string; renderer: string; options: Record<string, OptionValue>;
    table: boolean;                     // also a column of tables
  }[];
  codes: {                              // §6.5
    field: string; separator: string; label: string; names: Record<string, string>;
  } | null;
  layout: "focus" | "list" | "table";   // where everybody starts
  page_size: number;                    // 10–500; used by list and table
  filters?: Filter[];                   // §6.2: what everybody starts with; none if absent
};
```

It is described when the project is created (§2.1 step 6) and kept in `project.json`.
**Project info** shows it, and "Change…" opens an editor with the same controls, where "Use the
filters I have now" makes the coder's filters the ones everybody starts with. A change is
part of the work of whoever saves it, like codebook edits: it counts for everyone, the latest
one wins as a whole, and `project.json` stays as it was. Project info says who changed it and
when.

### 6.2 Filters

```ts
type Filter =
  | { kind: "field_is";     field: string; values: string[] }
  | { kind: "text";         query: string }
  | { kind: "coded";        by: Who; coded: boolean }
  | { kind: "has_code";     code: string; by: Who; has: boolean }   // a code or a group
  | { kind: "discuss";      by: Who }
  | { kind: "disagreement" };

type Who = "me" | "anyone" | "consensus" | string;   // or a coder; no consensus for `discuss`
```

| Filter | A unit matches when |
|---|---|
| `field_is` | the field's value equals one of the values exactly |
| `text` | any field contains the query (literal, case-insensitive) |
| `coded` | there are / are no codes on it from that coder, from anyone, or in the consensus |
| `has_code` | the code is / is not among them. A merged code stands for its target; a group for every code beneath it |
| `discuss` | that coder (or anyone) flagged it ("Flagged") |
| `disagreement` | at least two coders have coded it and their codings are not all identical |

The groups a coder stays in (§4.8) are `field_is` filters and the search is a `text` filter. A filter that names
a deleted code or an unknown coder matches nothing.

### 6.3 Grouping and order

- `group_by` puts units with the same value of one field together. Groups appear in
  natural order of that value ("P2" before "P10"), empty values last. With several fields
  there are groups within groups: a group is then the units that share all their values.
- Within a group (or overall, without grouping) the order is `source`, `sorted` by up to
  five fields in natural order, or `shuffled`.
- `shuffled` is a repeatable random order determined by the seed: the same for every
  coder, every time. "Reshuffle" picks a new seed.

These combine to cover the common walks: *every answer to one question, then the next
question* is `group_by: [question]`; *code snapshots in time order per student* is
`group_by: [student]`, `sorted` by timestamp; and *each participant's submissions, task by
task* is `group_by: [task, participant]`, `sorted` by submission number, which also gives
*each task, participant by participant* with the fields swapped (§4.8).

### 6.4 Renderers

Each shown field names a renderer.

| Renderer | Options | Shows |
|---|---|---|
| `text` | — | The text, line breaks preserved, codes named as `[[name]]` drawn as chips (§4.2), search matches highlighted |
| `featured` | — | As `text`, but larger and in a box of its own across the whole width, to set off the field that matters most, such as the answer being coded. In a table it keeps to the size of the cell |
| `code` | language | Source code with syntax colors and line numbers |
| `diff-prev` | language | What changed in this field compared with the **previous unit in the same group**, as a line diff; the first unit of a group is shown whole |

`diff-prev` is why grouping and order matter for code data: with `group_by: student` and
order by timestamp, each snapshot shows the student's changes since their last one. A
field may be shown twice, e.g. once as `code` and once as `diff-prev`.

### 6.5 Codes in the data

A field can list codes by name, for example suggestions made by a script. With the setup's
`codes`, they are shown like the codes of one more coder, called `label` ("Suggested"):

- A value is split at `separator`; the space around a name and upper or lower case do not
  matter. A name stands for the code called that, the first in the codebook if several are.
- They appear wherever a coder's codes do: on units, in the side-by-side codebook, in filters,
  Compare, Agreement, summaries and exports. They also count there like a coder's: for
  "anyone", for disagreement, and for "Accept unanimous".
- On the home screen and in Project info it is a coder like the others too. Only, it has no file
  of its own, so one cannot choose to be it.
- If a coder of that name has coded already, the field adds nothing: the suggestions were put into
  a coder file, and would be there twice.
- The names are those of one codebook, `codebook`, which Project info can choose once there are
  several (§5.7); the first one by default.
- Names that no code has are listed in Project info, which can add them to the codebook.
- Renaming a code keeps its suggestions: the old name is added to `names`, which says what
  names in the data mean where that differs from what codes are called now.

### 6.6 The default setup

No grouping, source order, every field shown with the `text` renderer and in tables, no codes
in the data, `focus` layout (one at a time), page size 50, no filters. A project without a setup (made by an earlier
version) is shown this way too.

### 6.7 AC

- The walks in §6.3 can be set up without writing anything by hand.
- The setup made in the wizard is in `project.json` and in no coder file; a new coder starts
  with it. Changing it in the app leaves `project.json` as it was and counts for everyone
  within 10 seconds.
- A shuffled order is the same for two coders and after reopening.
- A renderer this build does not know is drawn as text with a marker.
- Codes in the data show up on exactly the units that list them, also after the code is
  renamed.
- `diff-prev` on the snapshot fixture shows exactly the expected added and removed
  lines.

## 7. Compare and consensus

### 7.1 Compare

A table of units for a scope (all units, the units shown, or the current selection):
the fields the setup shows in tables, one column per coder with their coding, and
the consensus column. Rows where coders differ are marked. Show: **all**,
**disagreements** (as defined by the `disagreement` filter), or **unresolved** (no
consensus).

### 7.2 Consensus

- The consensus for a unit is one set of codes, shared by the team and editable by
  anyone. It never changes anybody's own coding.
- Per row: **Use Alex's** copies a coder's coding into the consensus; the consensus cell
  can also be edited directly with the code picker; clearing it removes the consensus.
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
- Consensus appears on units and in filters, summaries and
  exports.

## 8. Agreement

A tool the team runs whenever it wants; nothing is stored.

### 8.1 Inputs

- **Scope**: all units, the units shown (§4.8), or the current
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
| **Project (.zip)** | The whole project in one file ("project bundle", `FORMATS.md` §9): the main way to keep and pass on a project. First in the Export dialog, and on each project in the browser on the home screen |
| My coder file (JSON) | Only for a project in the browser (§11): the coder's own file, for a shared project folder |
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

## 11. Projects in the browser

A project opened from a `.zip`, or created "in this browser", is kept in a private working copy
inside the browser. This works in every browser, and is the only way in Firefox and Safari,
which cannot work in a folder.

- **Open**: choose the project's `.zip`; in Firefox and Safari also a project folder. It is
  read, not modified. Opening again later brings in other coders' newer work; no coding already
  in the working copy is ever lost by doing so. What the opened `project.json` says about the
  project replaces what the copy says, unless it is in an older format version. A project with
  other units under the same project id is refused.
- **Share your work**: in **Export** or on the home screen, download the project (.zip) and
  send it. Whoever opens it gets everyone's work in it. For a team that has a project folder,
  "My coder file" goes into its `coders/` folder instead.
- A dot on the Export button shows that there are changes since your last download; the
  dialog says so in words, and that your work is kept in this browser. Closing the tab with
  undownloaded changes asks for confirmation.
- **Safari may delete a site's stored data after seven days without use.** In Safari the
  Export dialog says so. Download the project at the end of every session.
- Creating a project ends by offering its `.zip`.
- **Remove from this browser** deletes the working copy (after warning about
  undownloaded changes, and offering the download). Use it on computers that are not yours.

Everything else behaves as in folder mode.

**AC**: a project can be opened from a `.zip` in all three engines, and from a folder in
Firefox and Safari's, coded, and the downloaded coder file, placed in a folder-mode project, shows
those codings; re-importing an older copy of the folder loses nothing.

## 12. Not in version 1

Stated so that their absence is a decision, not an oversight.

- Coding spans of text inside a unit (the file format reserves room for it).
- Undo/redo; per-code keyboard shortcuts.
- Re-importing or updating a project's data; editing unit text.
- Codes limited to certain questions.
- Blind coding; assignments; coding rounds; a done-marker.
- Agreement at group level; pooled κ; set-based α.
- Encryption or any app-level access control; authenticated identity.
- A desktop app; offline installation; mobile browsers.
- Importers for folders of files, non-UTF-8 CSV, images, audio or PDF.
- Machine-suggested codes.
