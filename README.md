# Annotation Station

A local-first tool for qualitative coding: a small team reads units of data (survey
answers, code snapshots), applies codes from a shared hierarchical codebook, compares
their work, records a consensus and measures agreement. It runs in the browser with no
server; a project is a folder of plain JSON files that the team shares however it likes.

> **Status: design phase.** There is no application code yet. This repository currently
> contains the architecture and specification. Nothing below can be run.

## Documents

| Read this | For |
|---|---|
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | The system: principles, components, how they interact, how they are tested |
| [`docs/SPEC.md`](docs/SPEC.md) | What version 1 does, feature by feature, with acceptance criteria |
| [`docs/FORMATS.md`](docs/FORMATS.md) | The on-disk formats and the rules for combining coders' files (normative) |
| [`crates/core/ARCHITECTURE.md`](crates/core/ARCHITECTURE.md) | The Rust core: modules, API, importer plugin interface, statistics |
| [`web/ARCHITECTURE.md`](web/ARCHITECTURE.md) | The web app: storage, sync driver, renderer plugin interface, screens |
| [`SECURITY.md`](SECURITY.md) | Trust boundaries, threats, accepted risks |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Milestones and what is deliberately left for later |
| [`CLAUDE.md`](CLAUDE.md) | Development conventions for this repository |

## Where to start implementing

Milestone M0 in [`docs/ROADMAP.md`](docs/ROADMAP.md): the Nix flake, the Cargo
workspace, the web scaffold, CI, and five short spikes that confirm the assumptions the
design rests on. `TESTING.md` and the `just` commands described in `ARCHITECTURE.md` §8
are created in that milestone; they do not exist yet.

## Development environment

`flake.nix` currently defines an empty dev shell (entered automatically with direnv, or
with `nix develop`). M0 fills it in.
