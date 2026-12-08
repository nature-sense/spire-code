// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! Re-export shim — the ESP Component Registry tool now lives in
//! [`spire_core::components::registry`].
//!
//! Extracted as part of consolidating shared app machinery into `spire-core`
//! (see `spire-core/docs/app-model-roadmap.md`, Phase 5). This module keeps every
//! existing `crate::build::registry::*` path working unchanged; it carries no
//! logic of its own (the registry tests moved with the code, since they exercise
//! private helpers).

pub use spire_core::components::registry::*;
