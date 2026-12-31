# Functional specification

Each section ends with **acceptance criteria (AC)**: statements that must be
demonstrably true for the feature to count as done.

## 1. Scope and glossary

### 1.1 What the app is for

A small team (2–5 people) codes up to about 5 000 units of text or source code. Each
person applies any number of codes from one shared, evolving codebook to whole units.
The team can compare their codings, record a consensus, measure agreement and export the
results.

### 1.2 Glossary

| Term | Meaning |
|---|---|
| **Project** | The data of one study and everything the team does with it. Kept in the browser, and passed on as one `.zip` file. |
| **Unit** | One codable item, e.g. one participant's answer to one question, or one code snapshot. Has an id and named fields. |
| **Field** | A named text value on a unit (`participant`, `question`, `response`, …). All fields are text. |
| **Importer** | A module that turns source files plus a few options into units. |
| **Codebook** | A tree of groups and codes that applies to every unit. A project starts with one and can have several; each coder codes with one of them (§5.7). |
| **Group** | A node of the codebook that organizes other nodes. Has a name, description and color. Cannot be applied to units. |
| **Code** | A leaf of the codebook that can be applied to units. Has a name, description and color. |
| **Coder** | A person working in the project. Identity is self-declared. |
| **Coding** | What one coder says about one unit: the set of codes they applied, or that **nothing applies**. |
| **Coded** | A coder has coded a unit when they applied at least one code to it or marked it *nothing applies*. |
| **Comment**, **flag** | A remark under a coder's name on a unit, a code or a group, which others can reply to, and an on/off marker a coder can put on a unit. |
| **Consensus** | A team-agreed coding of a unit, kept separately from every coder's own coding. |
| **Merging** | Taking somebody's copy of the project into my own, deciding about each change (§3.8). Two codes, groups or codebooks can be merged, too (§5.2, §5.7). |
| **Conflict** | Something that two copies changed without knowing of each other (§3.8). |
| **Left out** | Kept in the project, but not shown or counted until somebody brings it back (§3.7). |
| **Withheld** | Said by others about a unit that I have not coded yet, and not shown to me before I have, while units are coded independently (§4.11). |
| **To re-check** | Coded by me before the codebook or the unit changed (§4.12). |
| **Setup** | What the project says its data's columns are for: which ones group and order the units, which are shown and with which renderer, and which one holds codes. Shared by the team. |
| **Filter** | A condition on the units one coder looks at, for example "not coded by me". Personal and never saved. |
| **Layout** | How units are presented: `focus` (one at a time), `list` (cards) or `table` (rows). |
| **Renderer** | A module that draws one field of one unit (`text`, `featured`, `code`, `diff-prev`). |
| **Scope** | A set of units an analysis runs on: all units, the units shown, a selection, the current unit, or those coded in the last merge. |

## 2. Importing data

### 2.1 New-project wizard

The project is kept in the browser (§11).

1. **Source file.** Choose one file (`.csv`, `.tsv`, `.xlsx`). Each importer reads
   exactly one file.
2. **Importer.** Choose from the importers that accept that file type. Each shows a
   one-sentence description.
3. **Options.** A form generated from the importer. It updates as choices are made
   (choosing a sheet determines the column choices).
4. **Preview.** The first 20 units as they will appear, the total count, the field list,
   how many rows were skipped and why, and any warnings.
5. **What the columns are for.** Which ones group the units, which put them in order, which
   are shown and how, and whether one holds codes: the setup (§6). It starts with the default
   (§6.6) and becomes part of the project itself, not of anyone's work. If a change above
   gives the data other fields, this step starts over.
6. **Name and create.** Enter a project name, then your own name. The project opens, and its
   `.zip` is offered for download.

Units from other files can be added later (§2.7).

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
- The project's data file records importer, options and source file names.

### 2.7 Adding units later

**Project info → Add units from a file…** reads one more file with the importers above. It starts
with the importer of the last import and those of its options that fit the new file.

The file is compared with the project before anything is added. Each of its units is one of these:

| Unit of the file | What happens |
|---|---|
| **New**: the project does not have it | It is added |
| **Already there**, with the same values | Nothing |
| **Left out** by somebody (§3.7) | It stays left out |
| There **with other values** | I say, for all of them, whether the project keeps its values or gets those of the file. Codings, comments and flags stay either way |
| Its id is not there, but a unit with **exactly the same values** is | I say, for all of them, whether they are the same units, which are then not added again, or others |

- What the file has no column for stays as it is on the units that are there, and is empty on the new
  ones. A column that only the file has is empty on units that do not come with it. The app names
  such columns.
- Row numbers say nothing about the units of another file. So if no id columns are chosen, the
  units of a file that is added get ids made from what the file says and their row numbers. Two
  people who add the same file to their copies get the same units.
- The app shows how many units there are of each kind, the first 20 new ones, the first 20 whose
  values are there under another id, and what differs in the first 20 that have other values.
  Neither question has an answer preset, and nothing is added before both are answered.
- What is added is one import more, with the file's name, when and by whom. The project as it was
  is kept (§3.10), so adding units can be undone, which **Project info** offers right after it. The
  others get the units when they merge my copy (§3.8).
- Units come after those that are there in source order.
- Whoever has coded a unit that gets other values has it to re-check (§4.12).

AC: adding a file again finds nothing new in it; two people who add the same file have each unit
once after merging; units that are there change only if I say so; no coding is lost; the units of a
file without ids are never taken for others.

## 3. Opening a project and working together

### 3.1 Opening

- **Open project (.zip)** opens a project file. The project is then kept in the browser (§11).
  A project folder zipped by hand opens too, with a folder around the files and the files that
  operating systems add (`FORMATS.md` §9).
- A file is taken in whole or not at all. If anything in it is damaged, missing or from another
  version, it is refused with the reason and nothing is kept.
- A file of a project that is already in the browser is merged into it (§3.8). The app says so and
  asks who I am first.
- The home screen lists the projects in the browser. Each says how many of its units somebody
  has coded, in percent and as a number, the same for each coder by name, how many codes the
  codebook has, and when it was created and last saved here. These are read from the project
  each time and remembered nowhere.
- A project in the browser can be opened, downloaded as a `.zip` and removed. One that cannot
  be opened says why.

AC: a project passed on as a `.zip` holds the work of everyone who had it; the figures on the
home screen are those of the project; a project that cannot be opened is named as such, and can
be downloaded and removed.

### 3.2 Identity

- Every time a project opens, the app asks **who you are**: pick an existing coder or
  enter a name to join as a new one. The coder last used in this browser is preselected. Where nobody
  has used the project yet, nobody is: it came from somebody else. If I enter a name that is already
  there, the app points that out.
- Your name is always visible in the top bar, with **Switch coder**.
- A project is open in one tab of a browser at a time.
- Identity is not authenticated. Anyone who has the project can choose any coder.

### 3.3 Saving

- There is no save button. Changes are saved to your coder file, in the browser, half a second
  after you stop making them and at most two seconds after the first.
- The top bar shows **Saved**, **Saving…** or **Not saved**.
- If the browser cannot store a change, a banner says so at once, with the reason, and offers
  the download of the project, which has the change. Saving is tried again every few seconds.
- Closing the tab asks for confirmation while there are changes that are not saved or not
  downloaded (§11).

### 3.4 Seeing each other's work

- Everyone works in their own copy of the project. A copy holds everybody's work as it was when
  the copy was passed on. What they did since comes in by merging their file (§3.8).
- Other coders' codings, comments and flags are visible, unless units are coded independently
  (§4.11).
- **Project info** lists the coders. One whose computer's clock is far ahead is named in a
  banner, because times shown may then be off.

### 3.5 AC

- A project's files are readable JSON, in the browser and in the `.zip`.
- The app never modifies any file of a project other than the current coder's, except by taking in
  what other coders' own apps wrote when I merge (§3.8) and by going back to an earlier state
  (§3.10).
- A change that cannot be stored is said at once and can be downloaded.
- A second tab cannot open the project, change it or remove it.

### 3.6 Projects from another version

- A project made by an **older** version opens as it is. Only a new major version may need it to be
  ported first, with the tool that comes with that version (`VERSIONING.md`).
- A project made by a **newer** version is refused with "reload the page".
- A project in the browser that cannot be opened, for that reason or because it is damaged, is still
  listed, and says why. It can be downloaded as it is and removed.

AC: files from version 99.0 are refused with the reason, and nothing changes; the download of a
project that cannot be opened holds its files byte for byte.

### 3.7 What is left out

Work can be **left out**: it stays in the project, but is not shown, counted or exported until
somebody brings it back. This can be

- a coder, with everything they did;
- a coder's coding of one unit, with their flag on it;
- a comment;
- a unit, or all units that were added together, with everything about them.

Codes, groups and codebooks are deleted instead (§5.2, §5.7), which can be undone too.

- **Leave out…** is on a unit shown one at a time and beside a selection of units; in Project info it
  is on each coder and, while more than one counts, on each import. It says what will not count and
  asks. In Compare, each coder's codes for a unit have **Leave out**, which does not ask.
- Leaving out counts for everybody who gets the project, like an edit of the codebook, and anyone
  can bring back what anyone left out.
- A coding or comment that its coder changes afterwards counts again. Whoever codes a unit again
  starts from nothing, not from the codes that were left out.
- A comment that is left out but has replies stays, as "Comment left out", so they keep their place.
- **Project info** lists what is left out, by whom and when, with **Bring back** for each.
- Agreement and Compare say how many codings in their scope are left out, and whose.
- On a unit where my own coding is left out, the app says so, by whom and which codes it had, with
  **Count it again**.
- Nothing is erased: the texts and the work stay in every copy of the project. This is no way to
  remove a participant's data.

AC: work that is left out is in no list, count, figure or export except the project's `.zip`;
bringing it back restores it exactly.

### 3.8 Merging

Work comes together when one person takes another's project file into their own copy. They look at
everything that is new in it and decide what to take in. Nothing changes before they confirm, and
then all of it does, or nothing.

**What is new**

- What the file says like my copy is not shown.
- What my copy had already, and has changed since, is not shown either: there the file is behind.
  That is only counted ("Bob has not seen 14 of your changes").
- A change by somebody who knew what my copy says is an **ordinary change**. It is taken in unless
  I leave it out.
- Where both copies changed the same thing and neither knew of the other's change, there is a
  **conflict**. I have to settle it before I can merge.

Merging the same file again, or an older one, therefore shows nothing. Each change names who made
it, which need not be who sent the file.

**What can come in**

| Change | If I leave it out | To be settled when |
|---|---|---|
| A new coder | Nothing they did counts (§3.7) | |
| New work of a coder I left out altogether | The same. This is preset if the file does not know yet that I left them out | |
| A coding or flag, new or changed | It does not count (§3.7). What it was before does not come back. One that its coder took away is only shown | It is my own, and I coded the unit differently in both copies |
| Work somebody left out, or brought back | It counts, or does not, as before | |
| A comment, new or edited | It is not shown (§3.7) | |
| A new code or group | It goes to the trash | My copy has one with that name (below) |
| A code or group renamed, described anew, recolored, moved, merged or unmerged | It is as before | Both copies changed the same; or two moves or merges cannot both hold |
| A code or group deleted | It stays | My copy has changed or used it since. The same if I deleted it and the file has changed or used it since |
| Another order in a group | My order stays, also if both copies changed it | |
| A new codebook | It is among the deleted codebooks | |
| A codebook renamed, locked, unlocked or deleted | It is as before | Both copies changed the same; or it was locked or deleted, and my copy has changed it since |
| A consensus set, changed or cleared | It is as before | Both copies set a different one |
| Units added with an import | None of them counts (§3.7) | |
| A unit with other values, left out or brought back | It is as before | Both copies changed it |
| What the columns are for (§6), part by part, and independent coding | It is as before | Both copies changed the same part |

A conflict is settled by keeping mine or using theirs; a name or a description can also be written
anew. Of two moves or merges that cannot both hold (two groups moved into each other, a code merged
both ways), the one I decide for holds, and the other is taken back. A change that makes no
difference any more because of another choice, like the new name of a code whose deletion I take in,
is not shown.

Taking in the deletion of a group does not delete what I have put into it since. That moves up one
level.

**The same code made twice.** Two coders who build up a codebook apart often make the same code. A
new code or group can therefore be marked as **the same as** one of mine: they become one, with the
codings of both, my code's name, color and place, and the description I choose.

- One with the same name in the same place, regardless of case, is preset to be the same. If both
  have a description and they differ, I choose.
- With the same name elsewhere, I have to say whether it is the same.
- With a similar name, or if it is used on mostly the same units as one of mine, that is suggested.

**Locked codebooks.** Changes by somebody who did not know that a codebook is locked in my copy are
preset to be left out. I can still take them in; it stays locked. Taking in a lock sets the codebook
back to what it was when it was locked: that is said, and I have to settle it if whoever locked it
did not know of my changes. Unlocking a codebook later brings back nothing that a merge left out.

**My own work** from another copy, for example from a second computer, comes in like that of others.
My comments always do.

**What happens to my decisions.** They are my own changes, made on top of everybody's work. Nobody
else's work is altered. When others merge my file, my decisions are ordinary changes to them, which
they can take in or leave out in turn. So anyone can merge with anyone, in any order: once everyone
has taken in what the others decided, all copies say the same.

AC: every kind of change in the table is shown, can be taken in and can be left out; taking in all
of them gives what both copies together say, and leaving out all of them what my copy said before;
three copies that were changed and merged in any order agree after one of them has merged the
others and these have merged it.

### 3.9 The merge viewer

**Ways in**

- **Merge** in the top bar asks for a project file. Dropping one anywhere on the workspace does the
  same, and so does opening one on the home screen if its project is in this browser (§3.1).
- A file of another project is refused with the reason, as is one that could not be opened.

**What it shows**

- At the top: who made the file and when, how many changes still have to be decided, how many come
  in, how many are left out, and how many changes of mine the file does not know.
- On the left: the kinds of changes, each with how many there are: **To decide**, **Everything**,
  Project, Coders, Units, Codebooks, Codings, **Unlike mine** (codings of units that I coded
  otherwise), Consensus, Comments and **Left out**. A list can be restricted to one coder's changes.
- In the middle: the changes of one kind. Each says what it is about, what changes, who made it, and
  whether it comes in. If somebody left work out or brought it back, it says whose. If work that is
  left out in my copy was changed since, it says that. Codes and groups are shown as a tree, with the
  groups they are in.
- On the right: one of them in full, with what my copy says and what the file says, and for a
  conflict also what both said before. For a text it marks what differs. With a unit it shows its
  fields and everybody's codes on it, with a code how many units have it, with a deletion what goes
  with it, and with any of them the comments on it. It says what happens if I leave the change out.

**Deciding**

- Every change has **Take in** and **Leave out**, except those that are only shown.
- **Everything** and each kind have them for all that is in the list, or all of it by one coder.
  What has to be decided stays so. **To decide** has them for just that. **Unlike mine** has none:
  leaving out whoever disagrees would make agreement look better than it is.
- A conflict shows the values to choose from. Nothing is preset. A name or description can also be
  written anew; an empty name decides nothing.
- A new code or group comes in as one of its own, is **the same as one of yours**, chosen from a
  list with the likely ones first, or is left out. **Take in** takes it as it is proposed: one that
  is preset to be the same stays that, with the file's description if both have one.
- A **note** can be added to whatever is about a unit, a code or a group. It becomes a comment of
  mine there when I merge, so whoever made the change reads why.

| Key | Action |
|---|---|
| `↓`, `↑` | Next / previous change |
| `→` / `j`, `←` / `k` | Next / previous page |
| `t` | Take in |
| `l` | Leave out |
| `n` | Write a note |
| `Esc` | Back to the list, for example from a note |
| `u` | Next change that has to be decided |

**Finishing**

- **Merge** is there once nothing is left to decide. Without conflicts, choosing the file and
  confirming is all there is to do.
- **Finish later** goes back to my work. The file and what I decided stay in this browser until I
  go on, discard them or merge another file. What I decided about something that I change meanwhile
  is asked again.
- Afterwards the app says what came in, and offers to **go through the units that were coded
  differently**, which opens Compare with those of the units that came in, to **re-check** units that
  I coded before I knew of a change (§4.12), to **undo the merge** (§3.10), and to download my
  project, so that the others get what I decided.

AC: a file without conflicts is merged with two clicks; every conflict can be settled, everything
decided and the merge finished with the keyboard alone; a merge left for later goes on where it was
after the browser was closed; what was merged can be undone, and merged again with other decisions.

### 3.10 Earlier states

- Before a merge, and before units are added from a file (§2.7), the app keeps the project as it
  was, for the last ten times. **Merge** lists these states with when they were and what followed.
- **Go back** puts the project back to one of them. What was done since is then gone from it. The
  app asks first, and keeps the state it leaves too, so that going back can be undone.
- After going back to before the last merge, its file is there to be merged again, with what I
  decided. Files merged before that one have to be chosen again.
- They are only in this browser and in no file. Removing the project removes them.
- Merging, adding units and going back happen completely or not at all, also if the browser closes
  meanwhile.

AC: going back gives exactly the project that was there; a browser closed at any moment of a merge
leaves the project as it was before or as it is after.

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
  column counts them and opens them with the flag in a dialog, also where there are none yet.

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
- **Nothing applies** (`0`), above the codes in the panel and in the picker, says that I looked at
  the unit and no code fits. The unit then counts as coded. It can be chosen while there are no
  codes of mine on the unit, and goes away when I apply one. With a selection it marks the units
  that have no codes of mine, or, if all of those are marked, takes the marks away.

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
- The `text` renderer highlights the matches. (Code renderers do not.)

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
| `d` | Switch between the changes and the full code (§6.4) |
| `0` | Nothing applies |
| `s` | My codes are still right (§4.12) |
| `n` | Write a comment |
| `f` | Toggle my flag |
| `/` | Focus the search box |
| `Esc` | Close picker or dialog; clear search |

Keys act only when focus is not in a text field, a menu or a dialog. While I look at another
codebook than mine (§5.7), those that code (`c`, `0`, `s`) do nothing. There are no per-code hotkeys.

When a screen takes the place of another, and what I pressed to get there is gone, the keyboard goes
on from its title: from what came of a merge, or from what was added, if that is what is new. In a
review it goes on from the current change.

### 4.7 AC

- A unit can be coded, uncoded, annotated and flagged using the keyboard alone.
- Applying a code to 200 selected units results in one save and all 200 codings.
- A unit on which nothing applies counts as coded in every filter, count, agreement figure and
  export; one without any mark or code counts in none.
- Other coders' codings are shown beside mine, unless units are coded independently.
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
| Not coded | Units *not coded* / *coded* by me, another coder or anyone, or without / with a consensus |
| Nothing applies | Units on which nothing applies, for any of these |
| A specific code | Units that *have* / *do not have* a code, or any code of a group, from any of these |
| A column value | Units with one value of a field. A field with over 100 different values is for the search instead |
| Flagged | Units flagged by me, another coder or anyone |
| Disagreement | Units whose coders differ |
| No consensus | Units without a consensus |
| Another codebook | Units coded by me, another coder or anyone with another codebook than the one counted with (§5.7). Shown once there are several codebooks |
| To re-check | Units that I should look at again (§4.12) |

- Above the bar, each filter, and each group the coder stays in, is told in words, with a "×"
  to remove it. "Show all" removes them all, and the search.
- **A unit on the screen stays until the coder moves on**, even if it stops matching. Under
  "not coded", a second code can so be applied to the same unit, and going to the next unit
  skips none. Nothing but the coder's own moving changes which units are on the screen: their
  own changes do not, whatever filters they started with.
- Everybody starts with the filters of the setup (§6.1), if it has any.
- While units are coded independently, some filters find only units that I have coded (§4.11). The
  menu says so.
- Filters are the coder's own. They are saved nowhere, not even in the browser, because they
  can hold study data; they are gone when the project is closed. Only the setup's, which are
  part of the project, are saved: in the project.

AC: coding every unit under "not coded" visits each exactly once; filters by coder, code, group
and value show exactly the expected units; nothing of them is found in the project or the
browser's storage.

### 4.10 Settings

**Settings** (the gear, on the home screen and in the workspace) holds how the app looks. It is the
coder's own, remembered in this browser, and never part of a project.

- **Appearance**: light, dark, or as the system is set.
- **Theme**: four colors, from a list or any four one types or pastes, in any order. In the dark the
  darkest is the background and the lightest the text; in the light the reverse.
- **Accent**: one color for main buttons, focus, and what is chosen, pressed or checked; from a list
  or any.
- Text stays readable with any colors: one that would have too little contrast is adjusted.

AC: a choice shows at once, after a reload and in other tabs; every theme meets WCAG AA in the light
and the dark.

### 4.11 Coding independently

Agreement (§8) says most if nobody knew what the others had said. **Units are coded independently**
is a setting of the project, in Project info, the same for everybody. Anyone can turn it on and off,
and it reaches the others like every change of the project (§3.8). It is off at first.

While it is on:

- What others said about a unit is **withheld** from me until I have coded the unit: their codes,
  flags and comments, and the consensus. That they have coded it, and that there is a consensus, is
  not. The codes that came with the data (§6.5) are others', too.
- The workspace shows only my own work, also on units that I have coded. Otherwise the codes of
  others would appear with the first of several that I apply. It says how many others have coded
  the unit, and how many comments of theirs there are. On a unit that I have coded, **Compare**
  beside that opens Compare with this unit.
- Compare lists only units that I have coded, and says how many it does not list. **Accept
  unanimous** is about these, too, and no consensus can be set for others.
- A filter about what others said (nothing applies, a code, flagged, disagreement) finds only units
  that I have coded.
- The merge viewer and the list of what is left out say that there is something, but not what. Only
  what I have to decide is shown: a consensus that both copies set differently. The viewer does so
  already for the file that turns the setting on, unless I leave that out.
- Figures are not withheld. Agreement, Summary, how often a code is used and how much everybody has
  coded are the same for everybody, also for the few units that somebody selects. So are exports, and
  the Export dialog says that they have everybody's codes.

I have coded a unit if I coded it with the codebook that I look through. After I change to another
codebook, a unit that waits for review (§5.7) is one that I have not coded.

This is no access control: the project's file holds everything, and anyone can turn the setting off.

AC: with the setting on, nothing but figures, exports and a consensus that I have to decide about
tells what others said about a unit that I have not coded; once I have coded it, Compare shows all of
it; figures and exports are the same with the setting on and off (`e2e/test_independent.py`,
`crates/core/tests/suite/independent.rs`).

### 4.12 Re-checking

A codebook changes while units are coded with it. A unit is **to re-check** if, since I coded it or
last found my codes right,

- a code was added to the codebook;
- a code that I gave it was described anew, renamed, merged into another or deleted;
- its values changed (§2.7).

What somebody else changed counts from when it reached me, with a merge or with another codebook that
I changed to: they can have changed it before I coded the unit. What I change myself counts, too, but
for a new name and the first description of a code. A code that is restored or unmerged is not a new
one. If I say in a merge that somebody's code is the same as mine (§3.8), that only counts if my code
got another name or description by it.

- The codebook panel says how many units are to re-check. **What changed** lists the changes, each
  with how many units it is about. There I can **go through the units**, which sets the filter "To
  re-check" (§4.9), or say that **all are still right**.
- On such a unit, the panel lists what changed since I coded it, with new codes and descriptions as
  they are now. **Still right** says that my codes stand; it can be taken back. Changing them takes
  the unit from the list as well. With several units selected, both are about all of them.
- After a merge, the app offers to re-check units (§3.9).
- What is to re-check is my own list. Nobody else sees it.

AC: each kind of change makes exactly the units above to re-check, whether I made it, merged it or
got it by changing to another codebook; **Still right** and coding a unit anew each take it from the
list; later changes put it there again (`e2e/test_recheck.py`, `crates/core/tests/suite/recheck.rs`).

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
| Rename, describe, recolor | In a side sheet, which Enter in the name and Ctrl+Enter in the description save | |
| Move, reorder | Drag: onto a group = into it (at the end); between nodes = that position | Works across groups |
| Delete | Menu; confirmation states how many codes are beneath and how many codings will be hidden, across all coders | The node and everything beneath it disappear from the tree and from every coding |
| Restore | From the **Deleted / merged** list, which shows each deletion with who and when | The node returns with everything that was deleted along with it, codings included |
| Merge into… | Menu → choose a target of the same kind; confirmation states how many codings will count as the target | The source disappears. A code's codings, by every coder, count as the target; what is in a group shows in the target. A group merged into one that is inside it gives it its place |
| Unmerge | From the **Deleted / merged** list | The source returns to its place with its codings, or with what was in it and nobody moved since |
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
  units selected only the current coder's codes are shown (§4.4). **Nothing applies**, above the
  codes, is filled in gray the same way.
- **What a code means.** Pointing at a code or group that has a description, or reaching it
  with the keyboard, shows the description beside the panel. `Esc` hides it.
- **Counts.** Each code shows how many units carry it for the current coder and, on hover,
  per coder. Groups show the number of units carrying any code beneath them.
- **Comments.** A code or group with comments shows how many (§5.8).

### 5.5 AC

- Every action in §5.2 works by mouse and has a keyboard-reachable equivalent.
- Deleting a group with codings and restoring it returns the tree and every coder's
  codings exactly.
- After merging A into B, every filter, count, agreement figure and export treats A's
  codings as B's; after unmerging, as A's again. The same holds for groups and what is in them.
- Two coders adding codes to the same group at the same time both keep their codes.
- The concurrent cases in `FORMATS.md` §5.8 behave as stated there.

### 5.6 Side by side

**Side by side** gives the codebook a thin column for every coder, the current one first, and
one for the consensus, for the current unit. It is on by default when the project has more than one coder; the choice is the
coder's own and remembered in this browser.

- In a coder's column is a circle in the code's color if they applied the code, and nothing
  otherwise. Their names stand upright above the columns.
- While units are coded independently, there are no such columns (§4.11).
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
  then. Applying a code on such a unit moves it too. Nothing is dropped unseen. What is different
  in the new codebook can be a reason to re-check the units that moved over (§4.12).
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
  and another one if chosen there. Codings made with other codebooks are not counted, and the
  screen says how many. Every other screen uses one's own codebook. Consensus belongs to a
  codebook.
- **Deleting.** A codebook can be deleted, except the first one and the one I code with. It then
  is at the end of the list, under "Deleted", with **Restore**, and is offered nowhere else. The
  codings made with it stay as they are. Someone who still codes with it can go on, and is told.
- A split code shows as the deletion of the old code.

AC: switching to a copy moves every coding; after a code is deleted in the new codebook, its
codings wait for review until moved; a locked codebook refuses edits; a merge of two copies has
both sides' changes and asks about each conflict (`e2e/test_codebooks.py`,
`crates/core/tests/suite/codebooks.rs`).

### 5.8 Comments on codes

- Everyone can comment on a code or group, and reply, as on a unit (§4.2). **Comments…** in its menu
  opens them beside the units, as does the number on its row. A locked codebook can be commented on,
  too.
- They belong to the code or group in every codebook that has it, copies included (§5.7).
- Comments on a code that is merged into another one are shown with that one, as long as it is.
- A deleted code or group keeps its comments. The **Deleted / merged** list opens them, for example
  to see why it was deleted.
- A note that is written about a code in the merge viewer becomes such a comment (§3.9), so that
  whoever made the code reads why it was changed or left out.

AC: a comment on a code reaches the others with the next merge, and is there with the code in every
codebook, after it is deleted, and with its target after it is merged (`e2e/test_code_comments.py`,
`crates/core/tests/suite/comments.rs`).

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

It is described when the project is created (§2.1 step 5) and kept in `project.json`.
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
  | { kind: "nothing_applies"; by: Who }
  | { kind: "has_code";     code: string; by: Who; has: boolean }   // a code or a group
  | { kind: "flagged";      by: Who }
  | { kind: "disagreement" };

type Who = "me" | "anyone" | "consensus" | string;   // or a coder; no consensus for `flagged`
```

| Filter | A unit matches when |
|---|---|
| `field_is` | the field's value equals one of the values exactly |
| `text` | any field contains the query (literal, case-insensitive) |
| `coded` | it is / is not coded by that coder or by anyone, or has a / no consensus |
| `nothing_applies` | nothing applies, for that coder, for anyone, or by consensus |
| `has_code` | the code is / is not among the codes on it from any of these. A merged code stands for its target; a group for every code beneath it |
| `flagged` | that coder (or anyone) flagged it |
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
order by timestamp, each snapshot shows the student's changes since their last one.

Beside the name of a field drawn with `diff-prev` one can choose between **Changes** and **Full
code**, which draws it as `code` does. The choice is the coder's own. It holds for every unit, in every
layout and in Compare, and the browser remembers it.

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
in the data, `focus` layout (one at a time), page size 50, no filters. **New project**
starts from it.

### 6.7 AC

- The walks in §6.3 can be set up without writing anything by hand.
- The setup made in the wizard is in `project.json` and in no coder file; a new coder starts
  with it. Changing it in the app leaves `project.json` as it was and counts for everyone who
  gets the project afterwards.
- A shuffled order is the same for two coders and after reopening.
- A renderer this build does not know is drawn as text with a marker.
- Codes in the data show up on exactly the units that list them, also after the code is
  renamed.
- `diff-prev` on the snapshot fixture shows exactly the expected added and removed
  lines. "Full code" shows the whole snapshot in their place, also on the next unit and after
  reopening.

## 7. Compare and consensus

### 7.1 Compare

A table of units for a scope (all units, the units shown, the current selection, the current unit,
or the units that codes came in on in my last merge, as far as they count): the fields the setup
shows in tables, one column per coder with their coding, the consensus column, and one that counts
comments and flags and opens them. Rows where coders differ are marked.
Show: **all**, **disagreements** (as defined by the `disagreement` filter), or **unresolved** (no
consensus). While units are coded independently, only those that I have coded are listed (§4.11).

### 7.2 Consensus

- The consensus for a unit is one set of codes, or that nothing applies, shared by the team
  and editable by anyone. It never changes anybody's own coding.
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

- **Scope**: as in Compare (§7.1).
- **Coders**: any two or more; default is everyone who has coded at least one unit in
  scope.

### 8.2 What is compared

For each code, each coder's judgement on a unit is *present*, *absent*, or *missing*:

- present: the code is in their coding of the unit;
- absent: they coded the unit, without this code. Where nothing applies, that is every code;
- missing: they have not coded the unit at all, or their coding is left out (§3.7).

A unit that only one of the compared coders has coded cannot be compared and is not counted.

### 8.3 Output

- Header: units in scope; units not counted because only one compared coder coded them;
  units nobody coded; how many codings of each coder are left out.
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

Unless units are coded independently (§4.11), coders can see each other's codes. The figures then
describe agreement between codings that were not necessarily made independently, and the screen says
so.

### 8.4 AC

- The published reference examples produce the published values.
- Changing scope or coders changes the counts in the header consistently with the rows.
- Merged codes are counted as their targets; deleted codes are ignored.
- The exported CSV contains exactly the numbers shown.

## 9. Summaries

- Choose a **source** (one coder, or the consensus), a **scope** (§7.1), and optionally a
  **field** to break down by.
- A table in codebook order, indented by depth: for each code, the number of units in
  scope carrying it; for each group, the number carrying any code beneath it (a unit
  counts once). With a field chosen, one column per value of that field. The last row counts the
  units on which nothing applies.
- Percentages are of the units in scope that the source has coded; that number is shown.
- A field with more than 50 distinct values is refused for the breakdown.
- Export as CSV.

**AC**: counts equal a manual count on the fixture project; group totals never exceed
the number of coded units; the CSV equals the table.

## 10. Exports and codebook import

| Export | Content |
|---|---|
| Codes (CSV) | One row per applied code: `unit_id, coder, code, group_path`, for every coder and the consensus (coder `consensus`), and one with an empty `code` where nothing applies |
| Workbook (XLSX) | Sheet `codes`: the same rows. Sheet `codebook`: every group and code with its path, description and color |
| Codebook file | The codebook's structure, names, descriptions and colors, for importing into another project |
| **Project (.zip)** | The whole project in one file ("project bundle", `FORMATS.md` §9): the main way to keep and pass on a project. It says who made it and when, and is named after the project, that coder and the day. First in the Export dialog, and on each project in the browser on the home screen |
| Agreement, Summary (CSV) | From their own screens |

- Exports contain what is currently effective: merges applied, without deleted codes and without
  what is left out.
  The bundle instead holds the coders' files themselves, with everything in them.
- Exports are ordinary files the user chooses to create; the app does not track them.
- Importing a codebook file adds its nodes as new top-level nodes; nothing is matched by
  name, so importing into a non-empty codebook can create duplicates (which are marked).

Exact columns and file layouts: `FORMATS.md` §7–§9.

**AC**: each export of the fixture project equals its golden file; exporting a codebook
and importing it into a new project reproduces the tree, names, descriptions and colors;
no cell of the workbook is a formula.

## 11. Projects in the browser

Every project is kept in private storage inside the browser, the same in Chrome, Edge, Firefox
and Safari. The app has no access to the computer's files: it reads the ones the user chooses and
gives the browser files to download.

- **Share your work**: in **Export** or on the home screen, download the project (.zip) and
  send it. Whoever opens it gets everyone's work in it.
- A dot on the Export button shows that there are changes since your last download; the
  dialog says so in words. Closing the tab with undownloaded changes asks for confirmation.
- **Safari may delete a site's stored data after seven days without use.** In Safari the
  Export dialog says so. Download the project at the end of every session.
- Creating a project ends by offering its `.zip`.
- **Remove from this browser** deletes the project there (after warning about undownloaded
  changes, and offering the download). Use it on computers that are not yours.

**AC**: a project can be created, downloaded, and opened from its `.zip` in all three engines;
removing it leaves nothing of it in the browser.

## 12. Not in the app

Stated so that their absence is a decision, not an oversight.

- Coding spans of text inside a unit (the file format reserves room for it).
- Undo of single actions (a merge can be undone, §3.10); per-code keyboard shortcuts.
- Merging several files at once; several people working in one copy.
- Editing units in the app. New values come with a file (§2.7).
- Codes limited to certain questions.
- Assignments; coding rounds; a done-marker.
- Agreement at group level; pooled κ; set-based α.
- Encryption or any app-level access control; authenticated identity.
- A desktop app; offline installation; mobile browsers.
- Importers for folders of files, non-UTF-8 CSV, images, audio or PDF.
- Machine-suggested codes.
