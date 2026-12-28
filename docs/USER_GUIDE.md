# User guide

Annotation Station is for coding text and source code in a small team: you read units
(an answer, a code snapshot), apply codes from a shared codebook, compare what each of you
coded, agree on a consensus, and measure agreement.

- [Before you start](#before-you-start) and [how a team works with it](#how-a-team-works-with-it)
- [Start a project](#start-a-project) and [add data later](#add-data-later)
- [Open a project](#open-a-project)
- [Code](#code)
- [The codebook](#the-codebook)
- [Find your way through the units](#find-your-way-through-the-units)
- [Share your work](#share-your-work) and [merge what others did](#merge-what-others-did)
- [Look again after changes](#look-again-after-changes)
- [Compare and agree](#compare-and-agree) and [leave something out](#leave-something-out)
- [Code independently](#code-independently)
- [Agreement and summaries](#agreement-and-summaries)
- [Export](#export)
- [Change how it looks](#change-how-it-looks)
- [When something goes wrong](#when-something-goes-wrong)
- [What it does not do](#what-it-does-not-do)

## Before you start

**A project is one `.zip` file.** It holds your data, the codebook and everyone's codes. There is
no server and no account: while you work, the project is kept in your browser, and you
[send the file](#share-your-work) to share it.

**The app does not protect the project.** Anyone who has the file can read the data, and
anyone who uses your browser profile can open the project. Share it where only your team has
access, and remove it from computers that are not yours.

**Use a desktop computer**, with Chrome, Edge, Firefox or Safari.

## How a team works with it

1. One of you [starts the project](#start-a-project) from your data, sets whether you
   [code independently](#code-independently), and sends its `.zip` to the others. They
   [open](#open-a-project) it and say who they are.
2. Everyone codes in their own copy, all units or just some, and adds the codes they miss to the
   codebook.
3. From time to time you [send each other your project files](#share-your-work) and
   [merge](#merge-what-others-did) them. You see everything the others did: new codes, changed
   descriptions, codings, comments. You decide what comes into your copy, and settle what you both
   changed.
4. You send your file back, so that the others get what you did and decided.
5. When the codebook has changed, you [look again](#look-again-after-changes) at the units you coded
   before. Where you still differ, you [compare and agree](#compare-and-agree).

There is no main copy. Anyone can merge with anyone, in any order. The simplest is that one of you
merges everybody's files and sends the result to all: once everyone has taken it in, all copies say
the same.

## Start a project

1. **New project → Source file.** A `.csv`, `.tsv` or `.xlsx` file. CSV and TSV must be UTF-8
   (in Excel: "CSV UTF-8").
2. **Importer.** How rows become units:
   - **Long table**: your table already has one answer or snapshot per row;
   - **Wide table**: one row per participant and one column per question, as survey tools
     export it;
   - **Sheet per group**: a workbook with one sheet per participant.
3. **Options.** Choose **ID columns** if your data has them: they make unit ids readable
   and stable. Survey exports often have a second header row with the question texts; give
   it as the label row.
4. **Preview.** Check the number of units, the fields, and what was skipped and why.
5. **What the columns are for.** Which ones [group the units](#find-your-way-through-the-units),
   which put them in order, which to show and how (source code with syntax colors, for
   example), and whether one [already holds codes](#codes-that-came-with-the-data). This is
   kept in the project itself, for everybody who opens it.
6. **Names.** The project's name and your own. When the project is made, download it as a `.zip`
   for your team.

For data that has nothing to do with this one, start another project; you can
[carry the codebook over](#export).

### Add data later

**Project info → Add units from a file…** reads one more file, with the same choices as above. The
app compares it with the project and says how many units are new, already there, or there with other
values. It asks before it changes a unit you have, and codings stay in either case.

- Give the same **ID columns** as the first time, so that the app can tell which units you have.
- **Undo…** is in Project info right after it, and later under **Merge → Earlier states**.
- The others get the new units when they merge your file. If two of you add the same file, each unit
  is there once.

## Open a project

**Open project (.zip)**, then say **who you are**: choose your name, or "I'm new to this
project". Nothing checks this, so look at the name before you continue, above all on a
shared computer.

Projects you opened before are on the home screen. Each shows **how much is coded**: in all,
and by each coder. **Open** goes on with it, **Download** saves it as a `.zip`.

A project is open in one tab at a time. There is no save button: your work is kept as you go, and
the top bar says **Saved**.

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
| `0` | Nothing applies |
| `→` `←` or `j` `k` | Next or previous unit (focus layout) or page (list, table) |
| `]` `[` | Next or previous value of the inner grouping column, such as the participant |
| `}` `{` | Next or previous value of the outer one, such as the task |
| `u` | Next unit you have not coded |
| `↓` `↑` | Next or previous unit on the page |
| `x` | Tick the current unit |
| `n` | Write a comment |
| `f` | Flag the unit, or take the flag off |
| `s` | My codes are [still right](#look-again-after-changes) |
| `/` | Search |
| `Esc` | Close, or clear the search |

**To name a code in a comment**, or in the data, write it in double brackets: "I added
[[draws_on_c_cpp]] because…". It is then shown as the code's chip, in its color. A name that is
not a code stays as you typed it; so does one after the code is renamed, so rename references
too.

In one-at-a-time view, **Previous** and **Next** at the top of the unit go back and on, as the
arrow keys do.

**If no code fits**, click **Nothing applies** above the codes, or press `0`. The unit then counts
as coded: you looked at it, and none of the codes is right. A unit where you do neither counts as
*not coded yet* and is left out of agreement.

You see the others' codes as soon as they are in your copy, unless your team
[codes independently](#code-independently).

## The codebook

**Filled rows** are the codes on the unit you are reading: solid if you applied them, pale if
only others did. **Point at a code** to read its description.

A project starts with one codebook, and everyone can edit it at any time. **Groups** organize;
only **codes** are applied. Each entry's "⋯" menu has Edit, Move, Merge and Delete; you can
also drag entries.

- **Delete** hides an entry and its codings for everyone. **Restore** it under "Deleted /
  merged", and everything comes back.
- **Merge into…** makes all codings of one code count as another, or puts everything in one group
  into another. **Unmerge** separates them again.
- There is no undo. Restore, Unmerge and clicking a code again are how you take things back.
- To split a code: create a group, move the code into it, and add the new codes beside it.
- **Comments…** in the menu is the place to discuss a code: what it is for, or why you changed it.
  The number on a code's row says how many comments it has, and opens them.

Everyone edits the codebook in their own copy. When you [merge](#merge-what-others-did), you see
what the others changed, and decide.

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
- **Delete…** puts away a codebook nobody needs any more, except the first one and your own. The
  codings made with it stay. It is listed under **Deleted**, where **Restore** brings it back.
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
| What you still have to code | "Not coded", by me |
| Where you found no code that fits | "Nothing applies" |
| Everything with a certain code | "A specific code"; a group means any of its codes |
| Where a code is missing | "A specific code", does not have the code |
| What somebody else coded | "Not coded", changed to *coded*, by that person |
| Only units that failed to build, for example | "A column value" |
| What to talk about | "Flagged", "Disagreement" or "No consensus" |
| What to [look at again](#look-again-after-changes) | "To re-check" |

Above the bar you see which filters are on; "×" removes one, **Show all** removes everything.
The unit in front of you stays until you go on, even when a change means it no longer fits the
filters: you can give it more than one code. The filters are gone when you close the project. A
project can say which filters everybody starts with (next section).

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

## Share your work

1. **Export → Project → Download.** A dot on the Export button means there is something you have
   not downloaded.
2. Send the `.zip` to your team, or put it where you share files.
3. Whoever has the project already [merges](#merge-what-others-did) it. Whoever does not chooses
   **Open project (.zip)** on the home screen.

The file has everyone's work that is in your copy, not only yours.

**Download the project at the end of every session.** Until then, your work is in this browser
only. **Safari may delete it if you do not visit the app for seven days.** On a computer that
is not yours, use **Remove** on the home screen when you are done.

## Merge what others did

Click **Merge** in the top bar and choose the file you got, or drop it anywhere on the workspace.
Opening it on the home screen does the same if you have the project already. Nothing in your
project changes until you confirm.

You then see what is new in the file: on the left the kinds of changes, in the middle the changes
of one kind, and on the right one of them in full. If there is nothing to decide, click **Merge**
and you are done.

**Leave out what you do not want.** Everything comes in unless you say otherwise. **Take in** and
**Leave out** are on each change, **Take in all** and **Leave out all** above the list.

| You leave out | Then |
|---|---|
| Somebody's codes for a unit, or a comment | It does not count and is not shown, but stays in the project. You can [bring it back](#leave-something-out) |
| A new code or group | It goes to "Deleted / merged" |
| A new name, a move, a deletion, a consensus | It stays as you have it |
| New units | They do not count |

**Decide where you both changed something.** These changes are under **To decide**, and **Merge**
waits until all are settled. You see what it was before, what you have and what the file says, and
keep yours, take theirs, or write a name or description anew.

**The same code twice.** If you both made a code for the same thing, choose **The same as one of
yours**: the two become one, with the codings of both. The app proposes this for codes with the same
name, and suggests others with a similar name or on mostly the same units.

**Say why.** Write a **note** about a change. It becomes your comment on that code or unit, and the
other person reads it when they merge your file.

**Finish later** goes back to your work. The app keeps the file and your decisions; a click on
**Merge** goes on with it.

| Key | Does |
|---|---|
| `↓` `↑` | Next or previous change |
| `→` `←` or `j` `k` | Next or previous page of the list |
| `t` `l` | Take in, leave out |
| `u` | Next change to decide |
| `n` | Write a note; `Esc` goes back to the list |

**Afterwards** the app says what came in. From there you can go through the units that are now coded
differently, [re-check](#look-again-after-changes) units, and download your project. **Send it to the
others**: your decisions are changes in your copy, and they reach the others only when they merge
your file.

**To undo a merge**, click **Undo this merge…** under **Merge**. There, **Earlier states** has your
project as it was before each of the last ten merges. Going back drops what you did since; the
app keeps that state too, so you can return to it.

Merging the same file again, or an older one, changes nothing. If the app says "Bo has not seen 14
changes of yours", their file was made before they had your latest one: send it to them.

## Look again after changes

A unit that you coded before a code was added may need that code. If the codebook changes after you
coded, the codebook panel says how many **units to re-check** there are: because a code is new, or
because a code you gave them has another description or name, was merged or was deleted. New values
of a unit count, too.

- **What changed…** lists the changes. **Go through the units** shows only those units, each with
  what changed since you coded it.
- **Still right** (`s`) says that your codes stand. Changing them also takes the unit off the list.
- **All are still right** clears the whole list, if a change does not matter for what you coded.

This list is your own. Nobody else sees it.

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

### Leave something out

Some work should not count: a trial run, a coder who misread the task, a unit that is not an
answer. **Leave it out**, and it is not shown, counted or exported any more, for everybody who gets
the project from you.

| To leave out | Click |
|---|---|
| One coder's codes for a unit | **Leave out** below them in **Compare** |
| Everything a coder did so far | **Leave out…** beside their name in **Project info** |
| A unit | **Leave out…** at its top, in one-at-a-time view |
| Several units | Tick them, then **Leave out…** above the list |
| Everything from one file | **Leave out…** at that file in **Project info**, if the project has several |

**Project info → What is left out** lists it all, with who left it out and when. **Bring back**
undoes it, for everyone's work, not only yours. If a coder codes such a unit again, their new codes
count; on the unit they see that the old ones were left out, and can count them again themselves.

The others are asked. When they merge your file, it says whose work you left out, and each of them can
let it go on counting. When you merge theirs, it says if such work was brought back, or changed since.

Leaving out does not erase. The texts and the work stay in the project's file, so it is **not** the
way to remove the data of somebody who withdraws from your study.

## Code independently

Agreement tells most if nobody saw what the others had said. **Project info → Coding independently →
Units are coded independently** hides from you what others said about a unit until you have coded
it: their codes, flags and comments, and the consensus. You only see how many coded it. After that,
**Compare** shows everything about it.

- It is a setting of the project, for everybody. The others get it when they merge your file, so
  set it before you send the project out for the first time.
- The workspace shows only your own codes meanwhile, also on units that you have coded.
- Figures and exports have everybody's codes all the same.
- It helps you not to look; it does not keep anyone from it. The project's file has everything, and
  anyone can turn the setting off.

## Agreement and summaries

**Agreement** computes percent agreement, Cohen's κ, Fleiss' κ and Krippendorff's α for each
code, over all units, the units shown or the ticked units, and for the coders you choose.

- Only units that at least two of the chosen coders have coded can be compared. The header
  says how many cannot, and whose codes are [left out](#leave-something-out).
- "n/a" comes with the reason: for example, κ is undefined for a code nobody used.
- A code nobody used has 100% percent agreement, which raises the average of that column.
- If you could see each other's codes while coding, the figures describe agreement, not
  *independent* agreement. Say so when you report them, or [code
  independently](#code-independently) from the start.

**Summary** counts how many units carry each code and group, and on how many nothing applies, for
one coder or the consensus, and by the values of a field if you choose one.

## Export

| Export | For |
|---|---|
| **Project (.zip)** | [Sharing](#share-your-work) and backup: the whole project, comments included |
| Codes (CSV) | Statistics software: one row per applied code, and one with an empty code where nothing applies |
| Workbook (XLSX) | Excel and other spreadsheet programs |
| Codebook | Another project: "Import codebook…" in the codebook's "⋯" menu there |

Agreement and Summary have their own **Download CSV**. Open CSV files in a spreadsheet only
if you trust the data: a code or text that starts with `=` would run as a formula. The
workbook does not have this problem. Comments and flags are only in the project file.

## Change how it looks

Click the gear (**Settings**) to choose light or dark, a theme and an accent color. A theme is just
four colors: pick one from the list, or paste any four, for example `#222831 #393E46 #948979 #DFD0B8`.
Text stays readable whatever you choose. The settings are yours, in this browser only.

## When something goes wrong

| You see | Do this |
|---|---|
| **Not saved** | The browser could not store your work, often because its storage is full. Keep the tab open and click **Download the project** in the message: the file has everything. The app keeps trying |
| "This project is open in another tab" | Go to that tab, or close the project there |
| "This project cannot be opened: …" on the home screen | A stored file is damaged or from another version. **Download** saves the files as they are |
| A file cannot be merged | The message says why: it is of another project, damaged, or from another version of the app. Your project has not changed |
| A banner about a teammate's clock | Their computer's time is far ahead, so the times shown for their changes are wrong, and a change of theirs can win over a later one. Ask them to correct it |
| "(unknown code)" | A coder's file is missing from the project, for example because somebody took it out of the `.zip` by hand |

### After the app is updated

A project saved by a **newer** version than yours does not open: reload the page.

Projects made **before version 3.0** do not open either. The home screen still lists the ones in
this browser. **Download** saves their files as they are, and **Remove** deletes them. To finish such
a project, or to get its results out, [run the version that made
it](VERSIONING.md#running-an-older-version) and open the downloaded file there. You can take its
codebook with you: export it there (`codebook.json`) and import it into a new project.

## What it does not do

No coding of passages within a unit, no undo while coding, no assigning of units to coders, no
working in one copy at the same time, no accounts or encryption, no phones or tablets. The full
list is in [`SPEC.md`](SPEC.md) §12.
