// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! Shared domain helpers for the Wallpaper Hub crates.
//!
//! Kept dependency-free so the parser, renderer, kernel and Hub can all use the
//! same path/library/Steam rules without duplicating them or pulling in UI crates.

pub mod library;
pub mod paths;
pub mod steam;
