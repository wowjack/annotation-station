# Changelog

What changed in each release. Version numbers follow [`docs/VERSIONING.md`](docs/VERSIONING.md).

## 3.0.0

The first version made for a team that works apart: everyone codes in their own copy of a project,
and copies come together by merging.

**Breaking:** projects made by earlier versions do not open. They stay on the home screen, where they
can be downloaded as they are and removed. Finish or export them with the version that made them
([how to run it](docs/VERSIONING.md#running-an-older-version)). A codebook file from any version can
still be imported.

**Merging**

- **Merge** in a project takes a teammate's project file and shows everything that is new in it:
  coders, codes, groups, codebooks, codings, flags, comments, consensus, units and settings. Each
  change can be taken in or left out, one by one or many at once, by mouse or keyboard. Nothing
  changes before you confirm.
- What both of you changed is shown side by side and has to be decided.
- A code or group that both of you made can become one.
- A note on a change becomes a comment, so that the others read why.
- A merge can be left for later, and undone. The project as it was before is kept for the last ten
  times.
- Afterwards you can go through the units that are coded differently.
- Gone with this: opening a teammate's file no longer adds it to yours without asking, "Merge two
  projects" on the home screen, and working in a shared project folder.

**Also new**

- Units from more files can be added to a project. The app says which of them are new, and asks before
  it changes any that are there.
- **Nothing applies** says that you looked at a unit and no code fits. It counts as a coding, also in
  agreement and exports. `codes.csv` has a row without a code for it.
- Codings, comments, coders, units and imports can be left out, and brought back.
- Units can be coded independently: what others said about one is withheld until you have coded it.
- Units that you coded before the codebook or the unit changed are listed, to be looked at again.
- Codes and groups can be commented on.
- Groups can be merged, and codebooks deleted and restored.
- Exported projects are named after the project, who saved them and the day.

**Changed**

- A project is open in one tab at a time.

## 2.0.0

Published only briefly, then taken back.

## 1.x

Everything before 2.0, released without version numbers of its own. Its files have a number per
kind of file instead of a format version.
