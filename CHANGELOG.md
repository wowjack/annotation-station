# Changelog

What changed in each release. Version numbers follow [`docs/VERSIONING.md`](docs/VERSIONING.md).

## 2.0.0

**Breaking:** project files say `"version": "2.0"`. Annotation Station 1.x cannot open a file once
2.0 has saved it, so everyone working on a project needs 2.0 or later (reloading the page gets it).
2.0 opens every project made by 1.x.

- Every file carries the format version, the app release that last changed the formats. Files
  of older versions are converted step by step when they are read.
- Opening a project made by an earlier major version keeps its files as they were in the
  browser, then says what changed and what converting leaves behind before anyone works in it.
  Project info offers the kept files as a `.zip`.
- A project of every released version is frozen in the tests, which check that it still opens.

## 1.x

Everything before 2.0, released without version numbers of its own. Its files have a number per
kind of file instead of a format version (`docs/FORMATS.md` §1.2).
