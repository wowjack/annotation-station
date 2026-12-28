# Projects of released versions

`<version>/project/` holds the files of a project as that version of the app wrote them: what is in
its `.zip`. **They are never edited.** They stand for the projects that people have.

`<version>/expected/` is what the current build makes of it: what the app shows, and the exports.
`tests/suite/compat.rs` compares the two. After an intended change, regenerate it and read the diff:

```sh
BLESS=1 cargo test -p annotation-station-core --test suite compat::
git diff crates/core/tests/fixtures/compat
```

Projects from before 3.0 do not open, so `1.0/` and `2.0/` only have a codebook file each, as those
versions exported it.

A release that changes the formats adds a project of its own with `just freeze-fixture`
(`docs/VERSIONING.md`). It is the end of a small study by three people, written in `compat.rs`, that
uses every part of the formats.
