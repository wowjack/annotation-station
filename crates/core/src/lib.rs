//! Annotation Station core: all domain logic, with no I/O, clock or randomness of its
//! own. See `crates/core/ARCHITECTURE.md`.

/// Version of the core, which is also the app version recorded in `project.json`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
