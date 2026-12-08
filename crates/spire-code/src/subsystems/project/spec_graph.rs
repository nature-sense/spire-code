// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! Re-export shim — this module now lives in [`spire_core::app_model::spec_graph`].
//!
//! Deduped into `spire-core` (see `spire-core/docs/app-model-roadmap.md`,
//! Phase 1). Every existing `crate::subsystems::project::spec_graph::*` path keeps
//! working unchanged; this module carries no logic of its own.

pub use spire_core::app_model::spec_graph::*;
