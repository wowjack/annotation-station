1. Desktop app (Tauri). `web/src/lib/storage` is the only platform-specific code; the rest is reused as is
1. Span coding. Reserved `spans` member and the three guarantees in `FORMATS.md` §10
1. Undo / redo. Commands are explicit values; an inverse can be computed from the state before a command
1. Per-code keyboard shortcuts. A personal preference; needs no format change
1. Agreement at group level; pooled κ; set-based α. Statistics are generic over categories; roll-up already exists for summaries
1. Project encryption (a key pasted per project). Would wrap the existing documents in a new `format`; storage only sees bytes
1. Folder-of-files importer; other encodings; other layouts. The importer interface
1. Offline installation (PWA). The app is already static and makes no network requests at run time
1. Assignments: who codes which units, a shared part that everybody codes to measure agreement, and how far each has got. The filters and scopes that exist would show them
1. Sharing without the study data: a file with the codebook and the codings, but not the texts
1. Joining projects that were created apart from the same data, or two names of one person. Both need ids to be matched once, as codes made twice are when merging
1. Agreement over time, for example after each merge. The earlier states of a project are only kept in one browser and only ten of them
1. A shared folder that delivers files. It would offer teammates' newer files for merging, as opening their `.zip` does
1. Command-line tool (agreement, exports from a `.zip`). The core is a plain Rust library with no browser dependency
1. Consolidating the codebook so old coder files can be archived. A command that re-writes every winning shared register into the current coder's file
