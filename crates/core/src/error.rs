//! Errors returned by the core (`crates/core/ARCHITECTURE.md` §15).

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use crate::ids::{UnitId, truncate};

/// A stable identifier the UI can switch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub enum ErrorCode {
    /// A request is malformed or names something that does not exist.
    InvalidRequest,
    /// A project file is not valid (FORMATS §1–§4).
    InvalidFile,
    /// A project file was written by a newer version of the app.
    NewerVersion,
    /// A project file was written by an app older than this build can read.
    OlderVersion,
    /// A coder file belongs to another project.
    WrongProject,
    /// A limit of FORMATS §1.6 was exceeded.
    LimitExceeded,
    /// A source file cannot be imported as asked.
    ImportFailed,
    /// A command names a unit that is not in the project.
    UnknownUnit,
    /// A command names a node that is not live (deleted, merged away, or unknown).
    NotLive,
    /// A move would put a group inside itself.
    WouldCycle,
    /// A command would change a locked codebook.
    Locked,
}

/// An error: a stable code, a sentence for people, and structured context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(ts_rs::TS), ts(export, export_to = "types.ts"))]
pub struct CoreError {
    pub code: ErrorCode,
    pub message: String,
    /// Context such as `file`, `sheet`, `row`, `column`.
    pub detail: BTreeMap<String, String>,
}

impl CoreError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: BTreeMap::new(),
        }
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidRequest, message)
    }

    pub fn invalid_file(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidFile, message)
    }

    pub fn limit(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::LimitExceeded, message)
    }

    pub fn import(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ImportFailed, message)
    }

    pub fn unknown_coder(coder: &dyn fmt::Display) -> Self {
        Self::invalid_request(format!("there is no coder {coder}")).with("coder", coder)
    }

    pub fn unknown_unit(unit: &UnitId) -> Self {
        Self::new(
            ErrorCode::UnknownUnit,
            format!("there is no unit {:?}", truncate(unit.as_str())),
        )
        .with("unit", unit)
    }

    /// Says which file of a project it is about.
    #[must_use]
    pub fn in_file(mut self, path: &str) -> Self {
        self.message = format!("{path}: {}", self.message);
        self.with("file", path)
    }

    /// Adds one item of context.
    #[must_use]
    pub fn with(mut self, key: &str, value: impl ToString) -> Self {
        self.detail.insert(key.to_owned(), value.to_string());
        self
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;
