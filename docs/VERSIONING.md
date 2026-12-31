# Versions

Annotation Station follows [semantic versioning](https://semver.org): `MAJOR.MINOR.PATCH`. The version
is kept in two places that must agree: `version` in `[workspace.package]` of `Cargo.toml` and in
`web/package.json` (a web unit test checks this). Home and Project info show it.

Every push to `main` that passes all checks is deployed, and a reload always fetches the newest app,
so everyone who reloads works with the same version. What a version number tells is what a release
means for the projects that people have. These live on in `.zip` files and in each browser's storage,
long after the version that made them.

## What each kind of release may change

The **format version** (`FORMATS.md` §1.2) is `"MAJOR.MINOR"`, written in every file: the release
that last changed any file format. It is never above the app's version, and its major is always
the app's major.

| Release | File formats | Projects from before |
|---|---|---|
| Patch (`1.0.0` → `1.0.1`) | Stay as they are. Bug fixes only | Open |
| Minor (`1.0` → `1.1`) | May get additions; only then does the format version become `1.1` | Open as they are |
| Major (`1.x` → `2.0`) | May change in any way. The format version becomes `2.0` | Have to be ported, with [the tool that comes with the release](#breaking-changes-come-with-a-tool) |

A change is **breaking**, and needs a major version, if a project made before it would no longer open,
would lose something, or would come to say something else.

Whatever the release:

- No version opens a project from a newer version. It refuses with "reload the page".
- A file that cannot be read is never written over, and can be downloaded as it is.

A project of each version that changed the formats is kept as that version wrote it
(`crates/core/tests/fixtures/compat/`), and `crates/core/tests/suite/compat.rs` checks that it opens
and still says the same.

Data that is **not** in project files (in the browser's `localStorage`: the last coder, the place,
the layout, panel sizes, the theme, download digests) is disposable. Reading it checks every value
and falls back to the default on anything unexpected, so a new version never breaks on it. A key
whose meaning changes gets a new name. Projects kept in the browser are project files like any other.

## Breaking changes come with a tool

No major version is released without a tool that ports projects to it. The tool

- makes a new project out of an old one, and leaves the old one as it is;
- takes projects of every earlier version, going from each major version to the next;
- says what it changed, and what it could not carry over;
- is tested with the frozen projects of the earlier versions: `compat.rs` ports them, then checks them
  like any other.

The app refuses projects of an earlier major version and says where the tool is. Those kept in the
browser stay listed and can be downloaded, so that the tool can have them.

## Changing a file format

1. Change the parser and writer (`crates/core/src/format/`).
2. Raise `FORMAT_VERSION` (`crates/core/src/format/version.rs`) to the release's `MAJOR.MINOR`.
3. Something added has to be optional, and a file without it has to mean what it meant before.
   Anything else is a breaking change, and needs the tool.
4. Update `FORMATS.md`.
5. `just freeze-fixture` writes a project of the new version, and what it opens to. It is the end of
   the small study in `compat.rs`, which has to use every part of the formats: that test does not
   compile until a new part is accounted for, and fails while the study does not use it. The frozen
   projects of earlier versions are never changed. If what is read from one changes (`expected/`),
   that is what everybody with a project of that version will see.

`cargo test` fails while the format version's major is not the app's, while no project of the format
version is frozen, and while a frozen project does not open or says something else.

## Releasing

1. Choose the number by the table above; one release may hold several changes.
2. Set it in `Cargo.toml` and `web/package.json` (and `npm install --package-lock-only` in `web/`).
   The importers' golden files name it, too:
   `BLESS=1 cargo test -p annotation-station-core --test suite import::`. Nothing else in them may
   change.
3. If a format changed, follow the steps above.
4. Add the release to `CHANGELOG.md`.
5. `just check`, then push to `main`.
6. Tag it: `git tag v1.2.3 && git push origin v1.2.3`.
