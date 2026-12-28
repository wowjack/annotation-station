//! The core's integration tests, as one program: it is built once, and all of them run at the same
//! time.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used
)]

mod adding;
mod agreement;
mod codebooks;
mod commands;
mod comments;
mod common;
mod compat;
mod export;
mod import;
mod incoming;
mod independent;
mod left_out;
mod project;
mod properties;
mod recheck;
mod review;
mod robustness;
mod simulation;
mod starting_filters;
mod summary;
mod views;
mod worked_cases;
