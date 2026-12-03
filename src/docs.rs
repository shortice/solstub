//! User-facing documentation for solstub, embedded in the Rust binary.
//!
//! The [`crate::site`] generator turns these constants into the GitHub Pages site,
//! so the docs are versioned, tested and reviewed together with the parser.

pub mod config;
pub mod guide;
pub mod recipes;
pub mod reference;

pub use config::*;
pub use guide::*;
pub use recipes::*;
pub use reference::*;
