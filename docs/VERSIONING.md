# Versions

Annotation Station's version is `MAJOR.MINOR.PATCH` ([semantic versioning](https://semver.org)),
kept in two places that must agree: `version` in `[workspace.package]` of `Cargo.toml` and in
`web/package.json` (a core unit test and a web unit test check this). Home and Project info show it.

Every push to `main` is deployed, and a reload always fetches the newest app, so everyone who
reloads works with the same version. A version number says what a project made by one version can
expect from another.

## What a project can expect

Projects live on in `.zip` files, in folders and in each browser's storage, long after the
version that made them. So:

1. **Every version opens projects made by every earlier version**, by converting them. Conversion
   is never dropped: a project from 1.0 opens in 7.3.
2. **No version opens a project from a newer version.** It refuses with "reload the page", and it
   never writes over a file it cannot read (`FORMATS.md` §6).
3. **Crossing a major version is never silent.** Before anyone works in a project from an earlier
   major version, the app keeps the files as they were in the browser and says what changed
   (`SPEC.md` §3.8).

## What each kind of release may change

The **format version** (`FORMATS.md` §1.2) is `"MAJOR.MINOR"`, written in every file: the release
that last changed any file format. It is never above the app's version, and its major is always
the app's major.

| Release | Files | An older app | This app on older files |
|---|---|---|---|
| Patch (`2.0.0` → `2.0.1`) | No change: the format version stays. Bug fixes only | Opens everything this one writes | Opens them as they are |
| Minor (`2.0` → `2.1`) | May add to the formats. The format version becomes `2.1` | Of the same major: refuses files this one wrote, "reload the page" | Converts them without a word. **Nothing may be lost or mean something else** |
| Major (`2.x` → `3.0`) | May change the formats in any way. The format version becomes `3.0` | Refuses files this one wrote | Converts them after the notice. It may change or drop things, but only things the release notes and the conversion's losses say |

So a change needs a major version if it drops something a project holds, changes what something
already in a project means, or changes something an older version of the same major would read
wrongly rather than refuse. Adding something is a minor version, and so is everything a
conversion can carry over completely.

Data that is **not** in project files (in the browser's `localStorage`: the last coder, the place,
the layout, panel sizes, the theme, download digests) is disposable. Reading it checks every value
and falls back to the default on anything unexpected, so a new version never breaks on it. A key
whose meaning changes gets a new name rather than a conversion. Working copies of projects in the
browser are project files like any other.

## Changing a file format

1. Change the parser and writer of the current version (`crates/core/src/format/`).
2. Add one conversion step per kind of file that changed (`crates/core/src/format/migrate/`), with
   unit tests. A step records, in plain words, whatever it cannot carry over; in a minor version it
   must not have any.
3. Raise `FORMAT_VERSION` (`crates/core/src/format/version.rs`) to the release's `MAJOR.MINOR`.
4. For a major version, add its notes to `HISTORY` (`crates/core/src/format/history.rs`): what
   people will find different in a project made before it.
5. `just freeze-fixture`: freezes a project of the new version in
   `crates/core/tests/fixtures/compat/` and records what this build makes of every frozen project.
   Review the diff of every `expected/` folder; nothing in a `project/` folder is ever edited.
6. Update `FORMATS.md` (the current version, and the older one under "Older versions").

`cargo test` fails while the format version has no frozen project, or is not the app's major.

## Releasing

1. Choose the number by the table above; one release may hold several changes.
2. Set it in `Cargo.toml` and `web/package.json` (and `npm install --package-lock-only` in `web/`).
3. If a format changed, follow the steps above.
4. Add the release to `CHANGELOG.md`.
5. `just ci`, then push to `main`.
