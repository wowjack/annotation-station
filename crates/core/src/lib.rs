//! Annotation Station core: all domain logic, with no I/O, clock or randomness of its
//! own. See `crates/core/ARCHITECTURE.md`.

pub mod agreement;
pub mod codebooks;
pub mod codes_column;
pub mod command;
pub mod comments;
pub mod data;
pub mod diff;
pub mod error;
pub mod export;
pub mod format;
pub mod hash;
pub mod ids;
pub mod import;
pub mod incoming;
pub mod merge;
pub mod model;
pub mod options;
pub mod project;
pub mod query;
pub mod recheck;
pub mod session;
pub mod setup;
pub mod summary;
pub mod view;

/// Version of the core, which is also the app version recorded in `project.json`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
