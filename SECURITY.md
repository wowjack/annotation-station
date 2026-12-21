# Security

## 1. Posture in one paragraph

Annotation Station is a static web app with no server. Study data lives only in a folder
the user chooses (or, in Firefox and Safari, in that browser's private storage) and is
never sent anywhere. **The app does not provide access control.** Whoever can read the
project folder can read the study data, and whoever can write to it can change anything,
including other people's work. Protecting the folder is the job of the file system or
sync service it lives on. This was a deliberate decision by the project owner; app-level
encryption is listed as future work.

## 2. What is being protected

| Asset | Why it matters |
|---|---|
| Study data (participants' responses, code submissions) | May be personal or sensitive; usually covered by a research-ethics protocol |
| Coders' work (codings, comments, codebook, consensus) | Hours of irreplaceable human effort; research results depend on its integrity |
| The user's machine and browser | The app handles files from elsewhere and must not become a way in |

## 3. Trust boundaries

| Thing | Trust |
|---|---|
| The app's own code as served | Trusted. Its integrity depends on the repository, CI and hosting (§5). |
| Source files to import (`.csv`, `.tsv`, `.xlsx`) | **Untrusted input.** |
| Every file in a project folder, including coder files written by teammates | **Untrusted input** as bytes (may be malformed, truncated or crafted), even though teammates themselves are trusted collaborators. |
| Project bundles (`.zip`) | **Untrusted input.** |
| Coder identity | **Unverified.** Self-declared. |
| The browser and its sandbox | Trusted. |

## 4. Threats and controls

| # | Threat | Controls | What remains |
|---|---|---|---|
| T1 | A crafted or broken source file crashes or exploits the parser | All parsing is in Rust (memory-safe), using maintained parsers; the file size is checked before parsing, and rows, columns and cells while reading (XLSX through calamine's streaming cell reader, never a dense range); unit and value counts while building units; every failure is a returned error; no `unsafe`; property tests feed arbitrary, mutated and truncated files through every importer | A file within limits that is slow to parse delays one import. An `.xlsx` is a zip archive, and calamine inflates its shared strings and sheet XML without a size cap, so a small crafted workbook can still exhaust the tab's memory: the import fails as a crash, before any project file exists. **Accepted**; revisit if imports of untrusted workbooks become common |
| T2 | A crafted coder file or bundle corrupts state or the app | Strict schema with unknown members rejected; whole file rejected on any violation; id, stamp, length and count limits; bundle unpacking accepts only the exact paths of a project folder (at the top or in one folder; what operating systems add is passed over unread), refuses the whole bundle if any file is invalid, and bounds sizes before and while inflating; merging two bundles puts both through the same checks and stores nothing; a folder read into the browser contributes only those paths, each checked by the core before anything is stored; a codebook file is limited to 5 MB, 10 000 nodes and 50 levels, and an import that would make the coder's own file unreadable is refused; the core never panics on external bytes (property-tested) | A valid file with nonsense content is accepted as that coder's work (see T7) |
| T3 | Script injection through data (unit text, code names, comments, the setup) | Data is rendered only as text nodes; `{@html}`/`innerHTML` are banned with data; syntax highlighting produces tokens, not HTML; CSP allows scripts only from the app's origin, no inline script, no `eval`, and (Trusted Types) no HTML from strings | — |
| T4 | The app leaks study data over the network | CSP `connect-src 'self'` and no other allowed hosts, so the browser refuses requests elsewhere; no analytics, telemetry, external fonts, icons or CDNs; the only fetches are the app's own files | A compromised build could still navigate the tab to another site with data in the URL (see T5) |
| T5 | The served app is tampered with (dependency, CI or hosting compromise) | Few dependencies, each justified; lockfiles committed and installed exactly; `cargo audit` and `npm audit` in CI; GitHub Actions pinned by commit; deployment only from `main` | Users trust whatever the site serves on each visit. A lab that needs more can host a pinned build itself |
| T6 | Someone without permission reads the project folder | None in the app. Files are plain JSON by design | **Accepted.** Protect the folder with the drive's permissions and disk encryption |
| T7 | Someone with folder access alters or forges work, or acts as another coder | Each person's work is in their own file, so accidents are contained; nothing prevents deliberate edits | **Accepted.** Rely on the storage's version history and on trust within the team |
| T8 | Work is lost through a bug or a storage glitch | The app writes only the current coder's file, as a whole-file atomic replace; it never deletes files; it refuses to overwrite its own file when that file cannot be read or is from a newer version; on a core fault it stops writing; failures are persistent banners | The last ~2 s before a crash or forced close can be lost |
| T9 | Study data is left behind in a browser on a shared computer | Folder mode stores no study data in the browser (only preferences and folder handles; the progress on the home screen is read from the folder each time). A project opened from a `.zip` is a working copy in browser-private storage, in every browser. The home screen and the Export dialog say so, and it can be removed there, which also clears what `localStorage` remembers of the project. `localStorage` gets a SHA-256 of each coder's last downloaded file, never content | Anyone using the same browser profile can open the working copies, and sees the names and progress of their coders on the home screen |
| T10 | Browser deletes a working copy | `navigator.storage.persist()` is requested; an "undownloaded changes" indicator and a close-tab prompt | **Safari can delete a site's data after seven days without use.** Stated in the app; users must download the project each session |
| T11 | A cell in an export is executed as a formula by a spreadsheet program | The workbook export writes every cell as a string, never a formula (tested on names starting with `=`); the Export dialog says to use it for spreadsheet programs | CSV exports are written verbatim, so a code named `=…` would be a formula if the CSV is opened in a spreadsheet. **Accepted**; use the workbook export for spreadsheet programs. The same holds for the agreement and summary CSVs, which have no workbook form |
| T12 | The app obtains broader file access than needed | It asks only for the one folder the user picks, when they pick it; source files are read through ordinary file inputs; the background sync code holds an interface that can write exactly one file | — |
| T13 | The page is embedded in another site to trick clicks | `frame-ancestors` cannot be set from a `<meta>` policy and GitHub Pages does not allow custom headers | Low impact: an embedding page cannot read the app or its files. Revisit if hosting changes |
| T14 | Data or the setup makes the page slow or unresponsive (a huge value, a pathological diff or grammar input) | Import limits (FORMATS §1.6); the line diff refuses inputs over 2 MB or 50 000 lines, which bounds its slowest case at about 0.2 s natively; syntax colors are skipped for values over 200 000 characters and lines over 1 000 characters; all of it runs only for the units on the current page | A crafted dataset can still make a page slow (Shiki's regex engine has no time limit, and a huge value is drawn whole; one of more than 50 000 lines shown as changes in a table froze the page for 45 s in a test). Only the person viewing it is affected, and no data is lost |

## 5. Supply chain

- Dependencies are listed with their purpose in `ARCHITECTURE.md` §7 and
  `crates/core/ARCHITECTURE.md` §16. Adding one requires a written justification there.
- `Cargo.lock` and `package-lock.json` are committed. CI fails if `Cargo.lock` does not fit
  the manifests (`just lint`) and installs npm packages with `npm ci`.
- `just audit` (`cargo audit`, `npm audit`) runs on every push and every Monday. Known
  vulnerabilities and withdrawn crates fail it.
- shadcn-svelte components are copied into the repository and reviewed like any other
  source.
- The toolchain comes from the pinned Nix flake.
- Recommended repository settings: protect `main`, require CI to pass, restrict who can
  change workflows and Pages settings.

## 6. Requirements for implementers

1. Content-Security-Policy, delivered as a `<meta http-equiv>` in `index.html`:

   ```
   default-src 'none';
   script-src 'self' 'wasm-unsafe-eval';
   style-src 'self' 'unsafe-inline';
   img-src 'self' data: blob:;
   font-src 'self';
   connect-src 'self';
   worker-src 'self';
   form-action 'none';
   base-uri 'none';
   require-trusted-types-for 'script';
   trusted-types svelte-trusted-html default
   ```

   `e2e/test_security.py` checks in all three browsers that it is applied, and every other
   end-to-end test fails if it is violated.

   `'wasm-unsafe-eval'` is required to compile the WASM module. `'unsafe-inline'` for
   styles is the one relaxation, kept after M0 spike S5:

   - **S5 result.** With this policy, a production build rendering every component of
     the expected shadcn-svelte set (`web/ARCHITECTURE.md` §11), with each overlay
     opened, a pane dragged and a toast shown, produced **no violations** in Chromium,
     Firefox or WebKit; nor did the Vite dev server on initial load (Chromium).
   - **Why `'unsafe-inline'` is needed.** Positioning is *not* the reason: styles set
     from JavaScript through the style object (`style.cssText`, `setProperty`), which is
     how Svelte 5 applies dynamic `style` values and how floating-ui, paneforge,
     svelte-sonner and the scroll lock work, are not governed by `style-src`. Without
     `'unsafe-inline'` there are two violations: bits-ui's Command has a static
     `style="display: contents;"` in its markup, which Svelte creates from an HTML
     template (Firefox then drops the style); and paneforge adds a `<style>` element to
     force the resize cursor while a pane is dragged. The Vite dev server also injects
     all CSS as `<style>` elements.
   - **Alternative considered.** `'unsafe-hashes'` plus the hashes of those exact
     strings (eight of them) gave zero violations in production. It was rejected: the
     hashes depend on string literals inside third-party libraries, so any upgrade can
     silently break styling, and development would need a different policy. Inline
     styles cannot execute script, so the risk accepted is limited to CSS injection,
     which the text-only rendering rule (item 3) already prevents.
   - **Do not use** mode-watcher's `<ModeWatcher>` component (it emits an inline
     `<script>`, which `script-src` blocks) or any other component that injects script.
2. No run-time request to any origin other than the app's own. Every end-to-end test fails
   on any such request.
3. No `{@html}`, `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `eval`, `new Function`
   or `document.write` with any value derived from project files, source files or user
   input. Enforced by `just lint` (`check-no-html-sinks`), review, and Trusted Types (item 9).
4. In the core: no `unsafe`; no `unwrap`/`expect`/indexing on external data (both denied by
   the compiler and clippy, `Cargo.toml`); limits from `docs/FORMATS.md` §1.6 enforced;
   fuzz-style property tests for every parser entry point (`crates/core/tests/robustness.rs`).
5. The sync driver receives a `SessionStore`, never a `ProjectStore` (enforced by its type).
   An end-to-end test records every file the app writes or deletes over a session: only the
   current coder's.
6. The app never deletes a file in a user's project folder. The only code that deletes,
   `web/src/lib/storage/working-copies.ts` and `web/src/lib/storage/backups.ts`, reaches
   nothing but OPFS `projects/` and `backups/`.
7. No study data in `localStorage` or IndexedDB. OPFS is used only for projects
   kept in the browser (`docs/SPEC.md` §11) and for the files of a project as they were
   before the app converted them from an earlier major version (`docs/SPEC.md` §3.8). Those
   are study data too: anyone who uses the browser profile can download them from Project
   info, and they stay until deleted there or the project is removed from the browser.
8. Exports go through the core; the workbook writer never uses a formula API.
9. Trusted Types are enforced: the browser refuses any string given to an HTML or script
   sink unless a policy passes it. There are two policies. `svelte-trusted-html` is Svelte's
   own, for its compiled templates, which hold no data. `default`
   (`web/src/lib/trusted-types.ts`) passes exactly the cursor rules paneforge writes into a
   `<style>` while a panel is dragged, and refuses everything else. A dependency that starts
   using `innerHTML` therefore fails visibly. Browsers without Trusted Types ignore this; the
   other rules do not depend on it.

## 7. What users should do

- Keep project folders on storage whose access you control, with disk encryption on
  laptops. Treat exports and downloaded bundles with the same care as the folder.
- Use storage with version history if you can; it is the recovery path for mistakes and
  for tampering.
- Do not delete files in `coders/`: a coder file also carries the names of codes that
  coder created.
- On a shared computer, check the coder name in the top bar before coding.
- In Firefox or Safari, download your coder file at the end of every session, and use
  "Remove from this browser" on computers that are not yours.

## 8. Future work

- **Project encryption.** A random key per project, pasted by each coder, with files
  wrapped in an authenticated-encryption envelope using the browser's Web Crypto. It
  would address T6 and, partly, T7 (only key holders could write valid files). The
  costs are real: files stop being human-readable, a lost key means a lost project, and
  removing a person means issuing a new key.
- **Desktop build.** A signed desktop app removes the dependence on what the site serves
  on each visit (T5).

## 9. Reporting a problem

Open an issue in the repository. If the report includes anything sensitive, contact the
repository owner privately first.
