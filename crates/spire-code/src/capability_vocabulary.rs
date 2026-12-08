// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! Re-export shim — the board-capability **vocabulary** now lives in
//! [`spire_core::app_model::capability_vocabulary`].
//!
//! Extracted as part of consolidating the shared application model into
//! `spire-core` (see `spire-core/docs/app-model-roadmap.md`, Phase 3, and
//! `spire-core/docs/adr/0001-app-model-home.md`). This module keeps every
//! existing `crate::capability_vocabulary::*` path working unchanged; it carries
//! no logic of its own. The vocabulary data (`capabilities.yaml`) is embedded
//! from `spire-core/src/app_model/capabilities.yaml`.

pub use spire_core::app_model::capability_vocabulary::*;
