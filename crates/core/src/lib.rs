//! Annotation Station core: all domain logic, with no I/O, clock or randomness of its
//! own. See `crates/core/ARCHITECTURE.md`.

pub mod agreement;
pub mod codebooks;
pub mod codes_column;
pub mod combine;
pub mod command;
pub mod comments;
pub mod compat;
pub mod diff;
pub mod error;
pub mod export;
pub mod format;
pub mod hash;
pub mod ids;
pub mod import;
pub mod merge;
pub mod model;
pub mod options;
pub mod query;
pub mod session;
pub mod setup;
pub mod summary;
pub mod view;

/// Version of the core, which is also the app version recorded in `project.json`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
