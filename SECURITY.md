# Security

## 1. Posture in one paragraph

Annotation Station is a static web app with no server. Study data lives only in the browser's
private storage and in the `.zip` files the user downloads, and is never sent anywhere. **The app
does not provide access control.** Whoever has a project's file can read the study data and change
anything in it, including other people's work, and so can whoever uses the same browser profile.
Protecting the files is the job of the disk or the service they are kept on and sent by. This was a
deliberate decision by the project owner; app-level encryption is listed as future work.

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
| Project files (`.zip`) and every file in them, including coder files written by teammates | **Untrusted input** as bytes (may be malformed, truncated or crafted), even though teammates themselves are trusted collaborators. |
| Projects in the browser's storage | Checked like any other input each time they are opened. |
| Coder identity | **Unverified.** Self-declared. |
| The browser and its sandbox | Trusted. |

## 4. Threats and controls

| # | Threat | Controls | What remains |
|---|---|---|---|
| T1 | A crafted or broken source file crashes or exploits the parser | All parsing is in Rust (memory-safe), using maintained parsers; the file size is checked before parsing, and rows, columns and cells while reading (XLSX through calamine's streaming cell reader, never a dense range); unit and value counts while building units; every failure is a returned error; no `unsafe`; property tests feed arbitrary, mutated and truncated files through every importer | A file within limits that is slow to parse delays one import. An `.xlsx` is a zip archive, and calamine inflates its shared strings and sheet XML without a size cap, so a small crafted workbook can still exhaust the tab's memory: the import fails as a crash, before any project file exists. **Accepted**; revisit if imports of untrusted workbooks become common |
| T2 | A crafted project file corrupts state or the app | Strict schema with unknown members rejected; whole project rejected on any violation; id, stamp, length and count limits; unpacking accepts only the exact paths of a project (at the top or in one folder; what operating systems add is passed over unread), and bounds sizes before and while inflating; nothing is stored before all of it is checked; storage takes only those paths too; a codebook file is limited to 5 MB, 10 000 nodes and 50 levels, and an import that would make the coder's own file unreadable is refused; the core never panics on external bytes (property-tested) | A valid file with nonsense content is accepted as that coder's work (see T7) |
| T3 | Script injection through data (unit text, code names, comments, the setup) | Data is rendered only as text nodes; `{@html}`/`innerHTML` are banned with data; syntax highlighting produces tokens, not HTML; CSP allows scripts only from the app's origin, no inline script, no `eval`, and (Trusted Types) no HTML from strings | — |
| T4 | The app leaks study data over the network | CSP `connect-src 'self'` and no other allowed hosts, so the browser refuses requests elsewhere; no analytics, telemetry, external fonts, icons or CDNs; the only fetches are the app's own files | A compromised build could still navigate the tab to another site with data in the URL (see T5) |
| T5 | The served app is tampered with (dependency, CI or hosting compromise) | Few dependencies, each justified; lockfiles committed and installed exactly; `cargo audit` and `npm audit` in CI; GitHub Actions pinned by commit; deployment only from `main` | Users trust whatever the site serves on each visit. A lab that needs more can host a pinned build itself |
| T6 | Someone without permission reads a project file | None in the app. Files are plain JSON by design | **Accepted.** Protect the files with the drive's permissions and disk encryption, and send them only through services your data may use |
| T7 | Someone who has the project alters or forges work, or acts as another coder | Each person's work is in their own file, so accidents are contained. Everything new in somebody's file is shown before it comes in, with whose change it is, and a merge can be undone. Nothing prevents deliberate edits: a file can say anything in anyone's name, also in that of whoever merges it | **Accepted.** Rely on trust within the team and on keeping the files that were sent |
| T8 | Work is lost through a bug or a storage glitch | The app writes only the current coder's file, as a whole-file atomic replace, and a project is open in one tab at a time; a merge replaces all files completely or not at all, and the last ten states before one are kept; a project that cannot be read is never written to; on a core fault the app stops writing; a failed write is a persistent banner that offers the project for download, unsaved changes included | The last ~2 s before a crash or forced close can be lost. What was not downloaded is lost with the browser's storage (T10) |
| T9 | Study data is left behind in a browser on a shared computer | The home screen lists every project in the browser. Removing one there deletes it, its earlier states, the file somebody is merging into it, and what `localStorage` remembers of it. `localStorage` gets a SHA-256 of each coder's last downloaded file, never content | Anyone using the same browser profile can open the projects, and sees the names and progress of their coders on the home screen |
| T10 | Browser deletes a working copy | `navigator.storage.persist()` is requested; an "undownloaded changes" indicator and a close-tab prompt | **Safari can delete a site's data after seven days without use.** Stated in the app; users must download the project each session |
| T11 | A cell in an export is executed as a formula by a spreadsheet program | The workbook export writes every cell as a string, never a formula (tested on names starting with `=`); the Export dialog says to use it for spreadsheet programs | CSV exports are written verbatim, so a code named `=…` would be a formula if the CSV is opened in a spreadsheet. **Accepted**; use the workbook export for spreadsheet programs. The same holds for the agreement and summary CSVs, which have no workbook form |
| T12 | The app obtains broader file access than needed | It never asks for access to files or folders. It gets the files the user chooses, through ordinary file inputs, and hands over downloads. What runs in the background can write exactly one file of the open project (§6.5) | — |
| T13 | The page is embedded in another site to trick clicks | `frame-ancestors` cannot be set from a `<meta>` policy and GitHub Pages does not allow custom headers | Low impact: an embedding page cannot read the app or its files. Revisit if hosting changes |
| T14 | Data or the setup makes the page slow or unresponsive (a huge value, a pathological diff or grammar input) | Import limits (FORMATS §1.6); the line diff refuses inputs over 2 MB or 50 000 lines, which bounds its slowest case at about 0.2 s natively; syntax colors are skipped for values over 200 000 characters and lines over 1 000 characters; all of it runs only for the units on the current page | A crafted dataset can still make a page slow (Shiki's regex engine has no time limit, and a huge value is drawn whole; one of more than 50 000 lines shown as changes in a table froze the page for 45 s in a test). Only the person viewing it is affected, and no data is lost |
| T15 | In a project whose units are to be coded independently, a coder sees what others said about a unit before they have coded it | The core leaves it out of every answer to the screens, and property tests check that none tells it (`crates/core/ARCHITECTURE.md` §7.1) | **Accepted.** This helps coders not to look; it does not keep them from it. The file holds everything, exports and figures have it, one can go on as another coder, and anyone can turn the setting off |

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
   fuzz-style property tests for every parser entry point (`crates/core/tests/suite/robustness.rs`).
5. What saves in the background (`web/src/lib/session/saver.ts`) gets a function that writes one
   file, and no access to storage. There are two: the current coder's own file, and what they decided
   about the file they are merging, which is not part of the project. End-to-end tests record every
   file the app writes or deletes over a session, and while somebody goes through a merge: only
   these, and the file to merge itself.
6. The only code that deletes, `web/src/lib/storage/`, reaches nothing but the directories of projects
   in OPFS (`web/ARCHITECTURE.md` §4) and the folder handles that versions before 3.0 kept. The files
   of a project are deleted only with the project, or when all of them are replaced, and then the
   state before is kept.
7. No study data in `localStorage` or IndexedDB. OPFS is used only for the projects and what belongs
   to them: their earlier states and the files being merged. Removing a project removes these too
   (`docs/SPEC.md` §11).
8. Exports go through the core; the workbook writer never uses a formula API.
9. Trusted Types are enforced: the browser refuses any string given to an HTML or script
   sink unless a policy passes it. There are two policies. `svelte-trusted-html` is Svelte's
   own, for its compiled templates, which hold no data. `default`
   (`web/src/lib/trusted-types.ts`) passes exactly the cursor rules paneforge writes into a
   `<style>` while a panel is dragged, and refuses everything else. A dependency that starts
   using `innerHTML` therefore fails visibly. Browsers without Trusted Types ignore this; the
   other rules do not depend on it.

## 7. What users should do

- Keep project files on storage whose access you control, with disk encryption on laptops. Treat
  exports with the same care.
- Keep the files you send and receive for as long as the study runs: they are the way back from
  mistakes and tampering.
- Download the project at the end of every session. Until then your work is in one browser.
- On a shared computer, check the coder name in the top bar before coding, and use **Remove** on
  the home screen when you are done.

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
