# Testing and development

## Development environment

Everything is provided by `flake.nix` (Nix with flakes enabled; `x86_64-linux`):
Rust (version pinned in `rust-toolchain.toml`, with the `wasm32-unknown-unknown` target,
clippy and rustfmt), `wasm-bindgen-cli`, Node.js and npm, `just`, Biome, Python with
pytest and Playwright (using nixpkgs' Chromium, Firefox and WebKit builds) and ruff.

```sh
direnv allow        # once; afterwards the shell is entered on `cd`
# or
nix develop         # enter the shell by hand
```

The first entry downloads the toolchain. Web dependencies are installed from
`web/package-lock.json` by the `just` recipes that need them (`npm ci`, re-run only when
the lockfile changes). Rust crates are fetched by Cargo from `Cargo.lock`.

Start the app with `just dev`, then open <http://localhost:5173/annotation-station/>.

## Commands

| Command | Does |
|---|---|
| `just dev` | Build the WASM module (debug) and start the Vite dev server |
| `just build` | Release WASM module and production web build into `web/dist` |
| `just test` | Rust tests (`cargo test`) and Vitest |
| `just test-deep` | The core's property tests and simulation with 10 000 cases each (release build) |
| `just bench` | The core's performance budgets, timed in a release WASM build |
| `just e2e` | `just build`, then the end-to-end tests in Chromium, Firefox and WebKit |
| `just lint` | `cargo fmt --check`, clippy (native and wasm32), Biome, `svelte-check` + `tsc`, ruff, and the HTML-sink check |
| `just fmt` | Apply rustfmt, Biome and ruff fixes |
| `just gen` | Regenerate TypeScript types from Rust into `web/src/lib/core/types` |
| `just ci` | Everything CI runs: `lint`, `test`, `test-deep`, the generated-types check, `e2e` |
| `just clean` | Remove build outputs and `web/node_modules` |

CI (`.github/workflows/ci.yml`) runs `nix develop --command just ci` on every push and
pull request, so a green `just ci` locally means a green CI run.

## Kinds of tests

### Rust (`cargo test`)

The core is tested natively; no browser is involved.

- **Unit tests** go beside the code, in a `#[cfg(test)] mod tests` at the bottom of the
  module they test.
- **Integration tests, fixtures and golden files** go under `crates/core/tests/`
  (`crates/core/ARCHITECTURE.md` §17 lists what belongs there).
- `unwrap`, `expect`, `panic!` and indexing are denied by clippy in library code
  (`Cargo.toml`, `[workspace.lints]`) and allowed in tests (`clippy.toml`).

Run one test: `cargo test -p annotation-station-core <name>`.

**Golden files.** Importer cases live in `crates/core/tests/fixtures/import/<case>/`: a
`case.json` (importer and options), the source file (for `.xlsx`, a readable JSON
description from which the test builds the workbook), and `expected/` with the outputs
the import must produce byte for byte, or the error it must stop with. After an
intended change of behavior, regenerate them and read the diff before committing:

```sh
BLESS=1 cargo test -p annotation-station-core --test import
git diff crates/core/tests/fixtures
```

**Property tests** (`proptest`) run 256 cases each by default; `just test-deep` runs
10 000. A failure prints the shrunk input; if shrinking stops early, rerun the one test
with `PROPTEST_MAX_SHRINK_ITERS=100000`.

The session tests (`crates/core/tests/`):

| File | Checks |
|---|---|
| `worked_cases.rs` | Every row of FORMATS §5.8 and the writing rules of §6, with real sessions sharing a folder |
| `commands.rs` | Each command's preconditions and effects |
| `properties.rs` | Join laws, order independence, tree invariants, truncation, command stamps, "only what you move moves" |
| `simulation.rs` | Several devices, random commands and a faulty sync client, until they agree |

`tests/common/mod.rs` has the helpers: a four-unit project, a `Folder` with a `sync`
that does one driver cycle, `coder(…)` to join as a new coder, and `run(…)` to execute
a command written as JSON.

**Benchmark.** `just bench` builds `crates/bench` for WASM in release mode and times it
under Node against `crates/core/ARCHITECTURE.md` §18; it exits non-zero if a budget is
missed. It is not part of `just ci` (shared CI machines time too noisily); run it after
changing the merge, the session or the coder file writer, and record the results there.

### Web (Vitest, `web/tests/*.test.ts`)

Vitest runs in Node against the real WASM core, which tests load from its bytes with
`loadCoreSync` (see `web/tests/core.test.ts`). The WASM module must have been built:
`just test` does that; when running Vitest by hand, run `just test` once first.

Run one file: `cd web && npx vitest run tests/core.test.ts`.

### End to end (pytest-playwright, `e2e/test_*.py`)

The tests drive the production build served by `vite preview`. `just e2e` builds first;
`pytest e2e` alone reuses the existing `web/dist`.

Fixtures (`e2e/conftest.py`):

| Fixture | Gives |
|---|---|
| `page`, `context` | pytest-playwright's page and browser context |
| `app_url` | URL of the served app (one server per test session) |
| `core_version` | The workspace version from `Cargo.toml` |
| `fake_folder` | Makes `window.showDirectoryPicker` return a directory in the origin-private file system, shared by every page of the context: two pages are two coders on one folder |
| `pages_stay_clean` | Automatic. Fails the test if any page of its context logs a console error, throws, violates the Content-Security-Policy, or requests another origin |

Every test runs in all three browsers. Restrict a test with
`@pytest.mark.only_browser("chromium")` or `@pytest.mark.skip_browser("webkit",
reason=...)`, always with a reason when skipping.

- Run one browser: `just e2e -k chromium` (or `pytest e2e -k chromium` without rebuilding).
- Run one test: `pytest e2e -k test_shows_core_version`.
- Watch it: add `--headed --slowmo 500`; step through it with `PWDEBUG=1`.

`e2e/test_platform.py` does not test the app: it pins browser behavior the design
depends on (spikes S2 and S3 in `docs/ROADMAP.md`), so an engine update that breaks an
assumption fails there by name.

### Generated types

`just ci` runs `just gen` and fails if `web/src/lib/core/types` changed. After changing a
Rust type exported to TypeScript, run `just gen` and commit the result.

## Adding a test

1. Decide the level: domain logic → Rust; storage, driver or wrapper logic → Vitest;
   anything a user does in the browser → end to end.
2. Put it where the section above says, named after the behavior it checks.
3. Run it alone, watch it fail without the change it covers, then run `just ci`.

## Manual checks

Real disks and sync clients cannot be automated. A manual checklist for them is written in
milestone M3 (`web/ARCHITECTURE.md` §14.3) and kept in this file.
