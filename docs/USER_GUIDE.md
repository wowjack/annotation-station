# User guide

Annotation Station is for coding text and source code in a small team: you read units
(an answer, a code snapshot), apply codes from a shared codebook, compare what each of you
coded, agree on a consensus, and measure agreement.

- [Before you start](#before-you-start)
- [Start a project](#start-a-project)
- [Open a project](#open-a-project)
- [Code](#code)
- [The codebook](#the-codebook)
- [Views](#views)
- [Compare and agree](#compare-and-agree)
- [Agreement and summaries](#agreement-and-summaries)
- [Export](#export)
- [Firefox and Safari](#firefox-and-safari)
- [When something goes wrong](#when-something-goes-wrong)
- [What it does not do](#what-it-does-not-do)

## Before you start

**A project is a folder.** It holds your data and one file per coder. There is no server
and no account. You share the project by sharing the folder: a synced folder (OneDrive,
Dropbox, Nextcloud), a network drive, or by sending files.

**The app does not protect the folder.** Anyone who can open it can read the data, and
anyone who can change it can change everything. Put it where only your team has access.

**Use Chrome or Edge on a desktop computer** if you can. They work in the folder
directly. Firefox and Safari work too, with [a few extra steps](#firefox-and-safari).

## Start a project

1. **New project → Choose an empty folder.** Best inside the folder your team shares.
2. **Source file.** A `.csv`, `.tsv` or `.xlsx` file. CSV and TSV must be UTF-8 (in Excel:
   "CSV UTF-8").
3. **Importer.** How rows become units:
   - **Long table**: your table already has one answer or snapshot per row;
   - **Wide table**: one row per participant and one column per question, as survey tools
     export it;
   - **Sheet per group**: a workbook with one sheet per participant.
4. **Options.** Choose **ID columns** if your data has them: they make unit ids readable
   and stable. Survey exports often have a second header row with the question texts; give
   it as the label row.
5. **Preview.** Check the number of units, the fields, and what was skipped and why.
6. **What to look at.** Which fields matter and how to show them (source code with syntax
   colors, for example), which fields group the units, and which put them in order. This is
   kept in the project itself, as one or more [views](#views). Everybody who opens the
   project starts with the first one.
7. **Names.** The project's name and your own.

The data is imported once and cannot be changed or added to afterwards. For new data, start
a new project; you can [carry the codebook over](#export).

## Open a project

**Open project folder**, then say **who you are**: choose your name, or "I'm new to this
project". Nothing checks this, so look at the name before you continue, above all on a
shared computer. Projects you opened before are under "Recent projects".

There is no save button. Your work is written to your own file about two seconds after you
stop; the top bar says **Saved**. Your teammates' codes, notes and codebook changes appear
by themselves within seconds of reaching the folder.

## Code

Click a code in the **Codebook** panel to apply it, and again to take it off.

- In a table or list, tick one or more units first, or click into one. Shift-click ticks a
  range. "Select all in this view" ticks every page.
- With several units ticked, a click adds the code to all of them, or removes it if they
  all have it.

| Key | Does |
|---|---|
| `c` | Find a code by typing; Enter applies it and keeps the list open |
| `→` `←` or `j` `k` | Next or previous unit (focus layout) or page (list, table) |
| `↓` `↑` | Next or previous unit on the page |
| `x` | Tick the current unit |
| `n` | Write a note |
| `d` | Flag the unit for discussion |
| `/` | Search |
| `Esc` | Close, or clear the search |

**If no code fits, use a code that says so**, such as "None". A unit without any code counts
as *not coded yet*, not as "nothing applies", and is left out of agreement.

Everybody sees everybody's codes all the time; the app cannot hide them.

## The codebook

**Filled rows** are the codes on the unit you are reading: solid if you applied them, pale if
only others did. **Point at a code** to read its description.

There is one codebook per project, and everyone can edit it at any time. **Groups** organize;
only **codes** are applied. Each entry's "⋯" menu has Edit, Move, Merge and Delete; you can
also drag entries.

- **Delete** hides an entry and its codings for everyone. **Restore** it under "Deleted /
  merged", and everything comes back.
- **Merge into…** makes all codings of one code count as another. **Unmerge** separates them
  again.
- There is no undo. Restore, Unmerge and clicking a code again are how you take things back.
- To split a code: create a group, move the code into it, and add the new codes beside it.

Two people can edit at once. If both change the same thing, the later change wins.

## Views

A view decides which units you see, in which order, and how. A project comes with the views
described when it was created; they are listed first. Views are shared: if you change one, it
changes for everyone ("Save as new" makes another). Such changes are kept in your own file,
so the project's original description in `project.json` stays as it was.

| You want to | Set |
|---|---|
| Read all answers to one question, then the next | Group by the question field |
| Read one participant after another | Group by the participant field |
| Follow participants' submissions, task by task | Group by the task field, *then by* the participant field, order by the submission number, and show the code field with "Changes since previous" |
| Follow a student's code over time | Group by student, order by the timestamp field, and show the code field with "Changes since previous" |
| See only what you still have to code | Filter "Coded / not coded by", me, not coded |
| Avoid order effects | Order "Shuffled": random, but the same for everyone |

**Going through groups.** In a grouped view there is a picker for each field it groups by,
above the units. With the task and the participant as groups:

- pick a **task** to go through all participants' code for it;
- pick a **participant** to go through their tasks;
- pick **both** to go through that participant's submissions for that task.

`‹` and `›` go to the previous or next task or participant. The pickers only change what *you*
see. Compare, Agreement and Summary follow them when their units are "the view".

The layout is a **table** (overview, bulk work), a **list** of cards, or **focus** (one unit
at a time). Fields with source code can be shown with syntax colors or as changes since the
previous unit of the group. Filters and the search decide what "previous" is: with units
filtered out, the comparison is with the last one still shown.

## Compare and agree

**Side by side**, in the codebook panel, shows everyone's codes for the unit you are reading:
a column per coder, and under "Agree" how many of those who coded the unit applied each code.
Show only the codes "Where coders differ" to discuss them. In the **Consensus** column, click
a code to put it in or take it out, or click **Use** under a name to start from that person's
codes. To go through the units you differ on, use a view with the filter "Coders disagree".

**Compare** puts everyone's codes side by side and marks units where you differ. Show
only the **disagreements**, or everything still **unresolved**.

The **consensus** is what the team settles on for a unit. It is kept apart and never changes
anyone's own codes. Take over one person's codes, or edit it directly. **Accept unanimous**
sets it for every unit that at least two people coded identically. If such a unit already has
a different consensus, it is replaced; the app says how many before you confirm.

## Agreement and summaries

**Agreement** computes percent agreement, Cohen's κ, Fleiss' κ and Krippendorff's α for each
code, over all units, the current view or the ticked units, and for the coders you choose.

- Only units that at least two of the chosen coders have coded can be compared. The header
  says how many were left out.
- "n/a" comes with the reason: for example, κ is undefined for a code nobody used.
- A code nobody used has 100% percent agreement, which raises the average of that column.
- Because you can see each other's codes, the figures describe agreement, not *independent*
  agreement. Say so when you report them.

**Summary** counts how many units carry each code and group, for one coder or the consensus,
and by the values of a field if you choose one.

## Export

| Export | For |
|---|---|
| Codes (CSV) | Statistics software: one row per applied code |
| Workbook (XLSX) | Excel and other spreadsheet programs |
| Codebook | Another project: "Import codebook…" in the codebook's "⋯" menu there |
| Project bundle (ZIP) | Backup or handing over: the whole project, notes included |

Agreement and Summary have their own **Download CSV**. Open CSV files in a spreadsheet only
if you trust the data: a code or text that starts with `=` would run as a formula. The
workbook does not have this problem. Notes and discussion flags are only in the bundle.

In Chrome and Edge, unpack a bundle and open the folder. Firefox and Safari also open the
`.zip` itself.

## Firefox and Safari

These browsers cannot work in a folder, so the app keeps a private copy of the project in
the browser.

1. **Open project folder** (or a bundle). The folder is only read. The browser may call this
   an upload; nothing leaves your computer.
2. Code as usual.
3. **Download my coder file**, and put it into the project's `coders/` folder in place of the
   old one. **Do this at the end of every session.** The banner says whether there is
   anything you have not downloaded.
4. To see your teammates' newer work, close the project and open its folder again. Nothing
   you did is lost by that.

**Safari may delete the copy if you do not visit the app for seven days.** On a computer that
is not yours, use **Remove from this browser** when you are done.

## When something goes wrong

| You see | Do this |
|---|---|
| **Not saved** | The file could not be written: it is locked, the disk is full, or the browser lost access. The app keeps trying. Keep the tab open; click **Reconnect** if it is offered |
| **Saving is blocked** | Your own file is damaged or only half synced. Wait for the sync, or restore an earlier version from your drive's history. The app does not overwrite it |
| A banner naming a teammate's file | Their last readable work stays in use. It usually goes away when the sync finishes |
| "(unknown code)" | The file of the coder who made the code is missing from `coders/`. Put it back |
| "already open as … in another tab" | Go to that tab, or close it |
| `name (conflicted copy).json` in `coders/` | Leave it. The app combines it with your file. **Project info** says when it is safe to delete |

**Never delete a file from `coders/`**, also when someone leaves the team: it holds the names
of the codes they made.

## What it does not do

No coding of passages within a unit, no undo, no adding data later, no hiding of other
coders' codes, no accounts or encryption, no phones or tablets. The full list is in
[`SPEC.md`](SPEC.md) §12.
