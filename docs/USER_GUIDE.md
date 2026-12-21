# User guide

Annotation Station is for coding text and source code in a small team: you read units
(an answer, a code snapshot), apply codes from a shared codebook, compare what each of you
coded, agree on a consensus, and measure agreement.

- [Before you start](#before-you-start)
- [Start a project](#start-a-project)
- [Open a project](#open-a-project)
- [Code](#code)
- [The codebook](#the-codebook)
- [Find your way through the units](#find-your-way-through-the-units)
- [Compare and agree](#compare-and-agree)
- [Agreement and summaries](#agreement-and-summaries)
- [Export](#export)
- [Share a project](#share-a-project)
- [Change how it looks](#change-how-it-looks)
- [When something goes wrong](#when-something-goes-wrong)
- [What it does not do](#what-it-does-not-do)

## Before you start

**A project is one `.zip` file.** It holds your data, the codebook and everyone's codes. There is
no server and no account: while you work, the project is kept in your browser, and you
[send the file](#share-a-project) to share it.

**The app does not protect the project.** Anyone who has the file can read the data, and
anyone who uses your browser profile can open the project. Share it where only your team has
access, and remove it from computers that are not yours.

**Use a desktop computer**, with Chrome, Edge, Firefox or Safari. In Chrome and Edge, a team
with a synced folder can also [work in that folder](#work-in-a-shared-folder).

## Start a project

1. **New project → In this browser.** (Or [in a folder](#work-in-a-shared-folder) your team
   shares, in Chrome and Edge.) When the project is made, download it as a `.zip` for your team.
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
6. **What the columns are for.** Which ones [group the units](#find-your-way-through-the-units),
   which put them in order, which to show and how (source code with syntax colors, for
   example), and whether one [already holds codes](#codes-that-came-with-the-data). This is
   kept in the project itself, for everybody who opens it.
7. **Names.** The project's name and your own.

The data is imported once and cannot be changed or added to afterwards. For new data, start
a new project; you can [carry the codebook over](#export).

## Open a project

**Open project (.zip)**, then say **who you are**: choose your name, or "I'm new to this
project". Nothing checks this, so look at the name before you continue, above all on a
shared computer.

Projects you opened before are on the home screen. Each shows **how much is coded**: in all,
and by each coder. **Open** goes on with it, **Download** saves it as a `.zip`.

There is no save button. Your work is kept about two seconds after you stop; the top bar says
**Saved**.

## Code

Click a code in the **Codebook** panel to apply it, and again to take it off. The codebook
shows which codes the unit has: yours are filled in, and with **Side by side** everyone's are
in columns. **Flag** marks a unit, for example to come back to it; the filter "Flagged" finds
flagged units. In one-at-a-time view it is at the top, between **Previous** and **Next**.

**Comments** are at the bottom of the unit, each under its writer's name. Write one in the box
and click **Comment** (or press Ctrl+Enter). **Reply** answers a comment: the reply goes under
it, in the same thread. You can **Edit** and **Delete** your own comments, and nobody else's. In
the table, the comments column says how many a unit has; click it to read and write them.

- In a table or list, tick one or more units first, or click into one. Shift-click ticks a
  range. "Select all … shown" ticks every page.
- With several units ticked, a click adds the code to all of them, or removes it if they
  all have it.

| Key | Does |
|---|---|
| `c` | Find a code by typing; Enter applies it and keeps the list open |
| `→` `←` or `j` `k` | Next or previous unit (focus layout) or page (list, table) |
| `]` `[` | Next or previous value of the inner grouping column, such as the participant |
| `}` `{` | Next or previous value of the outer one, such as the task |
| `u` | Next unit you have not coded |
| `↓` `↑` | Next or previous unit on the page |
| `x` | Tick the current unit |
| `n` | Write a comment |
| `f` | Flag the unit, or take the flag off |
| `/` | Search |
| `Esc` | Close, or clear the search |

**To name a code in a comment**, or in the data, write it in double brackets: "I added
[[draws_on_c_cpp]] because…". It is then shown as the code's chip, in its color. A name that is
not a code stays as you typed it; so does one after the code is renamed, so rename references
too.

In one-at-a-time view, **Previous** and **Next** at the top of the unit go back and on, as the
arrow keys do.

**If no code fits, use a code that says so**, such as "None". A unit without any code counts
as *not coded yet*, not as "nothing applies", and is left out of agreement.

Everybody sees everybody's codes all the time; the app cannot hide them.

## The codebook

**Filled rows** are the codes on the unit you are reading: solid if you applied them, pale if
only others did. **Point at a code** to read its description.

A project starts with one codebook, and everyone can edit it at any time. **Groups** organize;
only **codes** are applied. Each entry's "⋯" menu has Edit, Move, Merge and Delete; you can
also drag entries.

- **Delete** hides an entry and its codings for everyone. **Restore** it under "Deleted /
  merged", and everything comes back.
- **Merge into…** makes all codings of one code count as another. **Unmerge** separates them
  again.
- There is no undo. Restore, Unmerge and clicking a code again are how you take things back.
- To split a code: create a group, move the code into it, and add the new codes beside it.

Two people can edit at once. If both change the same thing, the later change wins.

### Several codebooks

For a new round of coding, make a new version of the codebook instead of changing the one
everyone coded with. **Codebooks**, in the top bar, lists them all.

- **New codebook…** or **Copy…** makes one, empty or a copy. The panel names the codebook you
  code with.
- **Edit** shows another codebook in the panel to change it, without coding with it. **Back to
  your codebook** returns.
- **Code with this** switches. Your codings move with you if every code in them is still in the
  new codebook (renamed, moved or merged codes count). The others wait: the panel says how
  many, **Show them** finds them, and on each such unit the panel lists what becomes of each
  code. **Move** takes it over; codes that are gone are dropped only then.
- **Lock** a codebook that is done: you can still code with it and copy it, but nobody can
  change it until someone unlocks it. The list says who locked or unlocked it last.
- **What changed** lists what was added, deleted, renamed, moved, merged and so on between two
  codebooks.
- **Merge two codebooks** makes a new one with what each of them changed. Where both changed the
  same thing, choose a side or write the name or description yourself.

Compare, Agreement and Summary count with one codebook, yours unless you choose another, and say
how many codings made with other codebooks they leave out.

## Find your way through the units

**Going through groups.** The project says which columns group the units and put them in
order. The bar at the bottom has a box for each of these columns, and one for the unit. With
the task and the participant as groups:

- `‹` and `›` in a box go to the previous or next **task**, **participant** or **submission**.
  The next task opens on the same participant, if they did it.
- **Click the value** in a box to choose from a list, which also shows how much of each you
  have coded. Type to find one.
- **Only** keeps you within a value: only this participant, for example. Their tasks and
  submissions are then all there is, until you click it again.
- **⇄** swaps two columns: one participant after another, instead of one task after another.
- **Next uncoded** goes to the next unit you have not coded.

**Layout.** At the right end of the bar: **one at a time**, a **list** of cards, or a
**table** (overview, bulk work).

All of this, like the filters and the search, changes only what *you* see. Compare, Agreement
and Summary follow it when their units are "Units where …".

### Filters

**Filter** opens a menu. Units must match every filter in it.

| You want to see | Add |
|---|---|
| What you still have to code | "No codes", from me |
| Everything with a certain code | "A specific code"; a group means any of its codes |
| Where a code is missing | "A specific code", does not have the code |
| What somebody else coded | "No codes", changed to *any code*, from that person |
| Only units that failed to build, for example | "A column value" |
| What to talk about | "Flagged", "Disagreement" or "No consensus" |

Above the bar you see which filters are on; "×" removes one, **Show all** removes everything.
The unit in front of
you stays until you go on, even when a change means it no longer fits the filters: you can give
it more than one code, and a teammate's work never moves you elsewhere.
The filters are gone when you close the project. A project can say which filters everybody
starts with (next section).

### What the columns are for

**Project info → What the columns are for → Change…** changes the project's description: the
groups, the order, the fields shown, the layout everybody starts with (one at a time unless you
change it), the column with codes, and the filters everybody starts with: **Use the filters I
have now** takes yours. This is shared: it changes for everyone.

| You want to | Set |
|---|---|
| Read all answers to one question, then the next | Group by the question field |
| Follow participants' submissions, task by task | Group by the task field, *then by* the participant field, order by the submission number, and show the code field with "Changes since previous" |
| Avoid order effects | Order "Shuffled": random, but the same for everyone |
| Make the text being coded stand out | Show that field with "Featured text": larger, in a box across the whole width |
| Keep long texts out of the table | Untick "in tables" for that field |

With "Changes since previous", filters and the search decide what "previous" is: with units
filtered out, the comparison is with the last one still shown.

### Codes that came with the data

If a column lists codes by name, for example suggestions from a script, choose it under
**Codes in the data**. They then become the codes of one more coder with the name you give
("Suggested"), who is shown and counted like everyone else: in the codebook, on the home screen
and in Compare and Agreement. Because all units may have suggestions, the project can then be
"100% coded" from the start; look at each person's own figure.

Names that are not in the codebook are listed in **Project info**, where you can add them. If
you rename a code, its suggestions stay with it.

## Compare and agree

**Side by side**, in the codebook panel, shows everyone's codes for the unit you are reading:
each person, and the consensus, has a thin column with a circle for every code applied. To go
through the units you differ on, use the [filter](#filters) "Disagreement".

**Compare** puts everyone's codes side by side and marks units where you differ. Show
only the **disagreements**, or everything still **unresolved**.

The **consensus** is what the team settles on for a unit. It is kept apart and never changes
anyone's own codes. Take over one person's codes, or edit it directly. **Accept unanimous**
sets it for every unit that at least two people coded identically. If such a unit already has
a different consensus, it is replaced; the app says how many before you confirm.

## Agreement and summaries

**Agreement** computes percent agreement, Cohen's κ, Fleiss' κ and Krippendorff's α for each
code, over all units, the units shown or the ticked units, and for the coders you choose.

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
| **Project (.zip)** | [Sharing](#share-a-project) and backup: the whole project, comments included |
| Codes (CSV) | Statistics software: one row per applied code |
| Workbook (XLSX) | Excel and other spreadsheet programs |
| Codebook | Another project: "Import codebook…" in the codebook's "⋯" menu there |

Agreement and Summary have their own **Download CSV**. Open CSV files in a spreadsheet only
if you trust the data: a code or text that starts with `=` would run as a formula. The
workbook does not have this problem. Comments and flags are only in the project file.

## Share a project

1. **Export → Project → Download.** A dot on the Export button means there is something you have
   not downloaded.
2. Send the `.zip` to your team, or put it where you share files.
3. They choose **Open project (.zip)** and get everyone's work that is in it. When they send
   theirs back, close the project and open their file the same way.

**Opening a file only adds.** If you both coded in the meantime, you have both afterwards; nothing
of yours is lost, whichever file is newer. With several people, open each one's file and send
the result around.

**Download the project at the end of every session.** Until then, your work is in this browser
only. **Safari may delete it if you do not visit the app for seven days.** On a computer that
is not yours, use **Remove** on the home screen when you are done.

### Merge two reviewers' files

When two people coded their own copies of the same project, choose **Merge two projects** on the
home screen, select both `.zip` files, and download the merged one. It has both reviewers in it, and
your two files stay as they are.

Unlike opening a file, merging never picks a winner. If the data, the codebook, the use of the
columns or the consensus differ in a way that would change either copy, it stops and lists every
reason. Make the two the same in one of the copies, download it again, and merge. For this to work:

- Both start from the **same project file**. Two projects made separately from the same data cannot be
  merged.
- Each reviewer chooses **I'm new to this project** and their own name, rather than one that is
  already in the list.
- Add codes freely, but not two with the same name, and agree before you rename, move or delete codes
  that both of you have.

### Work in a shared folder

In Chrome and Edge the app can work in a project folder directly: **Open project folder**, or
**In a folder** for a new project. If your team syncs that folder (OneDrive, Dropbox, Nextcloud, a
network drive), everyone's codes, comments and codebook changes appear by themselves, and there are
no files to send.

- To start from a `.zip`, unpack it into the shared folder first.
- Someone with Firefox or Safari opens the folder with **Open project folder** too, but only gets
  a copy. They then put **Export → My coder file** into the project's `coders/` folder, in place
  of the old one, and open the folder again for newer work.

## Change how it looks

Click the gear (**Settings**) to choose light or dark, a theme and an accent color. A theme is just
four colors: pick one from the list, or paste any four, for example `#222831 #393E46 #948979 #DFD0B8`.
Text stays readable whatever you choose. The settings are yours, in this browser only.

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

### After the app is updated

Annotation Station opens projects made by every earlier version. When a project was made by an
earlier **major** version (say 1.x, now that this is 2.0), it first tells you what changed. It
also keeps the files as they were in this browser, before it converts anything:

- **Open and convert** goes on. From then on the earlier version cannot open the files this
  version saves, so make sure everyone on the team reloads the page to get the new version.
- **Download the files as they were (.zip)** saves them first, if you want your own copy.
- **Project info** › **Kept from earlier versions** offers them again later. Delete them there
  when you no longer need them.

A project saved by a **newer** version than yours does not open: reload the page.

## What it does not do

No coding of passages within a unit, no undo, no adding data later, no hiding of other
coders' codes, no accounts or encryption, no phones or tablets. The full list is in
[`SPEC.md`](SPEC.md) §12.
