// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! Re-export shim — the `ProjectQueryActor` and its project-query tools now live in
//! [`spire_core::subsystems::project::project_query`].
//!
//! Extracted as part of consolidating shared app machinery into `spire-core`
//! (see `spire-core/docs/app-model-roadmap.md`, Phase 5). This module keeps every
//! existing `crate::subsystems::project::project_query::*` path working unchanged;
//! it carries no logic of its own.

pub use spire_core::subsystems::project::project_query::*;
