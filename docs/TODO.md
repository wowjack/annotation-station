1. Iterative codebook support. Multiple named codebooks for one project. Reviewers can make their own codebook (empty or copy another one), compare codebooks, see what was added, deleted, changed, etc. This means codes should probably reference the codebook they come from, and make it easy to updatee codes to a newer codebook. Perhaps some kind of git-esque system for codebook version management. Not too complex, all I need is sequential codebooks and merging.
1. Desktop app (Tauri). `ProjectStore` is the only platform-specific interface; the web build is reused as is
1. Span coding. Reserved `spans` member and the three guarantees in `FORMATS.md` §10
1. Undo / redo. Commands are explicit values; an inverse can be computed from the state before a command
1. Per-code keyboard shortcuts. A personal preference; needs no format change
1. Agreement at group level; pooled κ; set-based α. Statistics are generic over categories; roll-up already exists for summaries
1. Project encryption (a key pasted per project). Would wrap the existing documents in a new `format`; the store interface is byte-oriented
1. Re-import / data updates. Unit ids are stable and chosen from id columns
1. Folder-of-files importer; other encodings; other layouts. The importer interface
1. Offline installation (PWA). The app is already static and makes no network requests at run time
1. Validation against a specific sync client; instant change detection. The driver only needs list/read/write; polling can be supplemented by `FileSystemObserver`
1. Command-line tool (agreement, export from a folder). The core is a plain Rust library with no browser dependency
1. Consolidating the codebook so old coder files can be archived. A command that re-writes every winning shared register into the current coder's file
