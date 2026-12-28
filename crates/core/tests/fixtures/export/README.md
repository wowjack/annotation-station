# Export fixture

`project/` is a project folder: seven units with two fields, and the files of two coders in
canonical form. It holds what exports can get wrong: nested groups, a code merged into
another, a deleted code still in a coding, a code no file defines, a unit nobody coded and one
on which nothing applies, names and text with commas, quotes, line breaks and non-ASCII
characters, and names that look like formulas.

`expected/` is what it exports to when Ana (`ana-0001`) asks. `annotations.xlsx.json` is
the workbook's cells as read back, so that no binary file is in the repository; the
bundle's expected content is `project/` itself.

Two suites use it: `tests/suite/export.rs` (the core) and `e2e/test_export.py` (downloads through
the app). After an intended change, regenerate and read the diff:

```sh
BLESS=1 cargo test -p annotation-station-core --test suite export::
git diff crates/core/tests/fixtures/export
```
