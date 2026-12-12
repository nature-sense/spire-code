// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! The **capability overlay** — `capabilities.yaml` in the application's config directory, read at
//! startup.
//!
//! The grammar ships embedded in [`spire_core::app_model::capability_vocabulary`], and embedded is
//! the **floor**: a file a person writes here can add a name, an `enum[...]` option or a whole
//! category, and can never remove or change the structure of anything the binary already validates
//! against. That asymmetry is the point — the file holds a person's *additions*, so an upgrade can
//! never be at odds with its contents, and a file written against an older release can only ask for
//! more than this binary knows, never for less.
//!
//! **Absent is the normal case**, and means the embedded grammar. Nothing is seeded into the config
//! directory: a copy would be a second grammar (the drift
//! [`Platform::default_platform_dir`](crate::platform::Platform::default_platform_dir) names) and it is
//! the copy that conflicts with every upgrade.
//!
//! The **config directory is per application** (`~/.spire/<app>`), so this is `spire-code`'s own
//! overlay over the shared grammar: `spire-esp32` reads a file of its own from its own directory, and
//! a name added for a board authored here is not in force there until it is added there too. One
//! overlay for both applications is a shared-base-dir question, not a second grammar, and is named
//! rather than quietly assumed.
//!
//! This is a module of its own rather than lines inside [`crate::capability_vocabulary`] because that
//! file is a shim which carries no logic of its own, and *where the file lives* is this application's
//! fact rather than the shared crate's.

use std::path::{Path, PathBuf};

/// The file an overlay is read from: `$SPIRE_VOCABULARY_FILE` when it is set (tests, CI, containers),
/// else `capabilities.yaml` in the config directory — the one `platforms/`, `boards/` and `chips/`
/// already live in.
pub fn vocabulary_file() -> PathBuf {
    let override_value = std::env::var("SPIRE_VOCABULARY_FILE").ok();
    file_from_override(override_value.as_deref(), &spire_core::config::config_dir())
}

/// The precedence [`vocabulary_file`] applies, as a function of its two inputs.
///
/// Split out so it is testable without touching the process environment — and a **file** override
/// rather than a store *directory*, which is where the boards/chips precedent stops applying: the
/// overlay is one grammar layered over another, not a set of independent entries that could be
/// resolved one by one. An empty or blank variable is unset, as `Platform::default_platform_dir`
/// reads its own.
pub fn file_from_override(override_value: Option<&str>, config_dir: &Path) -> PathBuf {
    match override_value.map(str::trim) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => config_dir.join("capabilities.yaml"),
    }
}

/// What a read did. The caller logs it, so "nothing to add" and "I could not read it" never become
/// the same silence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    /// No file: the embedded grammar stands.
    Absent,
    /// The file was accepted. It may add nothing — an overlay that only restates the grammar is not an
    /// error, it is a file with no additions — and what it did add is now in force.
    Installed,
    /// The file exists and was refused **whole**, so the embedded grammar stands. Each entry is a
    /// refusal naming the path and the property it refused.
    Refused(Vec<String>),
}

/// The overlay document at `path`, or `None` when there is no file there.
///
/// The distinction [`Platform::load_registry`](crate::platform::Platform::load_registry) draws between
/// an absent store and an unreadable one, for the same reason: *"I have no additions"* and *"I could not
/// read my additions"* are different answers, and only one of them is normal. So a path that exists and
/// cannot be read — a directory, a permission bit — is an `Err` rather than `None`, and a broken file is
/// loud instead of silently meaning "no overlay".
pub fn read(path: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

/// Read and install the overlay at `path`.
///
/// `Err` only when the file exists and could not be read; a **refusal** is an `Ok(Overlay::Refused)`,
/// because it is a fact about a person's file rather than a failure of the app.
pub fn install_at(path: &Path) -> Result<Overlay, String> {
    let Some(text) = read(path).map_err(|err| format!("cannot read {}: {err}", path.display()))?
    else {
        // A file that is gone restores the embedded grammar, which is why an empty document means
        // "nothing installed": the overlay is a file a person may delete, so "gone" has to mean
        // "gone" rather than "last time's names".
        crate::capability_vocabulary::install("").map_err(|refusals| refusals.join("; "))?;
        return Ok(Overlay::Absent);
    };
    match crate::capability_vocabulary::install(&text) {
        Ok(()) => Ok(Overlay::Installed),
        Err(refusals) => Ok(Overlay::Refused(refusals)),
    }
}

/// Install the overlay and log what happened — the one entry point both callers use, so the startup
/// phase and the FFI's own boot cannot disagree about which file is read or what a refusal means.
///
/// A refused overlay is **loud and harmless**: the refusals go out at `warn` with the paths named and
/// the embedded grammar stands, because a merge that silently dropped a line would turn a typo back
/// into the silent absence the whole vocabulary exists to prevent.
pub fn install_and_report() -> Result<Overlay, String> {
    let path = vocabulary_file();
    let outcome = install_at(&path);
    match &outcome {
        Ok(Overlay::Absent) => {
            tracing::debug!(
                "capability overlay: no {} - the embedded grammar stands",
                path.display()
            );
        }
        Ok(Overlay::Installed) => {
            tracing::info!("capability overlay installed from {}", path.display());
        }
        Ok(Overlay::Refused(refusals)) => {
            tracing::warn!(
                refusals = ?refusals,
                "capability overlay in {} refused whole - the embedded grammar stands; an overlay may add a name, an `enum[...]` option or a category, and never retype or remove one",
                path.display()
            );
        }
        Err(err) => {
            tracing::warn!("capability overlay: {err} - the embedded grammar stands");
        }
    }
    outcome
}

#[cfg(test)]
mod overlay_path_tests {
    use super::*;

    /// The file a person edits, resolved without touching the process environment: a set variable is
    /// the file, an unset one is the config directory, and a blank one is **unset** rather than a path
    /// named "" — the reading `Platform::default_platform_dir` already gives its own variable.
    #[test]
    fn the_overlay_is_named_in_the_config_directory_unless_a_file_says_otherwise() {
        let config = PathBuf::from("/config/spire-code");
        assert_eq!(
            file_from_override(None, &config),
            PathBuf::from("/config/spire-code/capabilities.yaml")
        );
        assert_eq!(
            file_from_override(Some("   "), &config),
            PathBuf::from("/config/spire-code/capabilities.yaml")
        );
        assert_eq!(
            file_from_override(Some("/elsewhere/vocabulary.yaml"), &config),
            PathBuf::from("/elsewhere/vocabulary.yaml")
        );
    }

    /// The read, and the difference that matters: **absent** is `None` (the normal case) while
    /// present-and-unreadable is an `Err`, so a broken file cannot pass for "no additions". Nothing
    /// here installs anything — the process-global is exercised by
    /// `tests/capability_overlay_tests.rs`, which has a test binary to itself.
    #[test]
    fn the_overlay_is_read_from_the_file_a_person_edits() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let path = tmp.path().join("capabilities.yaml");

        assert_eq!(
            read(&path).expect("an absent overlay is not an error"),
            None
        );

        let document = "categories:\n  sensing:\n    pressure: { unit: \"enum[kpa, hpa]\" }\n";
        std::fs::write(&path, document).expect("write");
        assert_eq!(read(&path).expect("read").as_deref(), Some(document));

        // A directory where the file belongs is *not* "no overlay".
        let directory = tmp.path().join("not-a-file");
        std::fs::create_dir(&directory).expect("mkdir");
        assert!(
            read(&directory).is_err(),
            "an unreadable path must not read as absent"
        );
    }
}
