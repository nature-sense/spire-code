// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! The versioned decision record — now shared, living in `spire_core::decision`.
//!
//! This module is a re-export so every `super::decision::*` /
//! `crate::subsystems::project::decision::*` path is unchanged. The `Decision`, its `Source` doors,
//! `fingerprint`, and `DesignFreshness` are defined once in `spire-core`, shared by every spec that
//! carries this provenance structure.

pub use spire_core::decision::*;
