# Versions

Annotation Station's version is `MAJOR.MINOR.PATCH` ([semantic versioning](https://semver.org)),
kept in two places that must agree: `version` in `[workspace.package]` of `Cargo.toml` and in
`web/package.json` (a core unit test and a web unit test check this). Home and Project info show it.

Every push to `main` is deployed, and a reload always fetches the newest app, so everyone who
reloads works with the same version. A version number says what a project made by one version can
expect from another.

## What a project can expect

Projects live on in `.zip` files and in each browser's storage, long after the version that made
them. So:

1. **Every version opens projects made by every version before it**, by converting them. A project
   from 1.0 opens in 7.3. A project of each version that changed the formats is kept as that version wrote it (`crates/core/tests/fixtures/compat/`), and
   `crates/core/tests/suite/compat.rs` checks that it opens and still says the same.
2. **No version opens a project from a newer version.** It refuses with "reload the page".
3. **A file that cannot be read is never written over.**

## What each kind of release may change

The **format version** (`FORMATS.md` §1.2) is `"MAJOR.MINOR"`, written in every file: the release
that last changed any file format. It is never above the app's version, and its major is always
the app's major.

| Release | Files | An older app | This app on older files |
|---|---|---|---|
| Patch (`1.0.0` → `1.0.1`) | No change: the format version stays. Bug fixes only | Opens everything this one writes | Opens them as they are |
| Minor (`1.0` → `1.1`) | May add to the formats. The format version becomes `1.1` | Of the same major: refuses files this one wrote, "reload the page" | Converts them without a word. **Nothing may be lost or mean something else** |
| Major (`1.x` → `2.0`) | May change the formats in any way. The format version becomes `2.0` | Refuses files this one wrote | Converts them, and says what it changed or dropped before anyone works in the project |

So a change needs a major version if it drops something a project holds, changes what something
already in a project means, or changes something an older version of the same major would read
wrongly rather than refuse. Adding something is a minor version, and so is everything a
conversion can carry over completely.

Data that is **not** in project files (in the browser's `localStorage`: the last coder, the place,
the layout, panel sizes, the theme, download digests) is disposable. Reading it checks every value
and falls back to the default on anything unexpected, so a new version never breaks on it. A key
whose meaning changes gets a new name rather than a conversion. Projects kept in the browser are
project files like any other.

## Changing a file format

1. Change the parser and writer (`crates/core/src/format/`).
2. Raise `FORMAT_VERSION` (`crates/core/src/format/version.rs`) to the release's `MAJOR.MINOR`.
3. Convert files of every earlier version, one step per version, before they are
   parsed. There is no such code yet, because there is nothing to convert yet.
4. Update `FORMATS.md`.
5. `just freeze-fixture` writes a project of the new version, and what it opens to. It is the end of
   the small study in `compat.rs`, which has to use every part of the formats: that test does not
   compile until a new part is accounted for, and fails while the study does not use it. The frozen
   projects of earlier versions are never changed. If what is read from one changes (`expected/`),
   that is what everybody with a project of that version will see.

`cargo test` fails while the format version's major is not the app's, and while no project of the
format version is frozen.

## Releasing

1. Choose the number by the table above; one release may hold several changes.
2. Set it in `Cargo.toml` and `web/package.json` (and `npm install --package-lock-only` in `web/`).
3. If a format changed, follow the steps above.
4. Add the release to `CHANGELOG.md`.
5. `just ci`, then push to `main`.
6. Tag it: `git tag v1.0.0 && git push origin v1.0.0`.
