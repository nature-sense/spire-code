// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! **A capability name is a line in a file a person can open** — through the door `spire-code`
//! offers.
//!
//! `capabilities/vocabulary` is the catalogue every picker reads, and the coordinator's answer is
//! what the app itself answers rather than a copy of it. The test walks one name through that door:
//! `sensing.pressure`, which the embedded grammar deliberately does not carry (it has `imu` and
//! `temperature`, not a pressure sensor), is **absent** while no file exists, **present** once the
//! overlay is installed, **absent again** when the file is deleted, and still absent when a file
//! that tries to *change the structure of* rather than add is refused whole.
//!
//! Absent **first**, which is the ordering that makes the middle step mean anything: a catalogue
//! that already carried the name would satisfy the installed step alone and prove nothing.
//!
//! A test binary of its own, because `install` writes a **process-global** and the lib's unit tests
//! share one process — the `spire-core` precedent (`tests/capability_overlay_tests.rs` there) is
//! the same reason.

mod common;

use common::mock_sender;
use spire_actor::ActorSystem;
use spire_code::actors::{CoordinatorActor, CoordinatorMessage};
use spire_code::capability_overlay;

/// Scopes `$SPIRE_VOCABULARY_FILE` to a fixture and restores it on drop — the structure
/// `capability_profile_tests.rs` uses for the store directories.
struct VocabularyFileGuard {
    previous: Option<String>,
}

impl VocabularyFileGuard {
    fn set(path: &std::path::Path) -> Self {
        let previous = std::env::var("SPIRE_VOCABULARY_FILE").ok();
        std::env::set_var("SPIRE_VOCABULARY_FILE", path);
        Self { previous }
    }
}

impl Drop for VocabularyFileGuard {
    fn drop(&mut self) {
        match &self.previous {
            Some(value) => std::env::set_var("SPIRE_VOCABULARY_FILE", value),
            None => std::env::remove_var("SPIRE_VOCABULARY_FILE"),
        }
    }
}

/// The overlay a person with a BMP280 writes, in the shorthand the embedded file is written in.
const OVERLAY: &str = "categories:\n  sensing:\n    pressure: { unit: \"enum[kpa, hpa]\" }\n";

/// What the app answers for `capabilities/vocabulary`, through the real coordinator — the same
/// envelope the UI receives, so anything asserted here is reachable from the app.
async fn catalogue() -> serde_json::Value {
    let system = ActorSystem::new();
    // Every dependency is a sink: the catalogue arm reads the vocabulary and nothing else, which is
    // the property worth having — a picker that needed the graph could offer a name a graph this
    // process has not seeded would refuse.
    let (coord, _join) = system.spawn(CoordinatorActor::new(
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
        mock_sender(),
    ));
    let (tx, rx) = tokio::sync::oneshot::channel();
    coord
        .send(CoordinatorMessage::HandleRequest {
            method: "capabilities/vocabulary".to_string(),
            params: serde_json::json!({}),
            response_tx: tx,
        })
        .await
        .expect("the coordinator is alive");
    rx.await.expect("the coordinator answers")
}

/// Whether the catalogue offers `path` — the question a picker asks of it.
fn catalogue_has(reply: &serde_json::Value, path: &str) -> bool {
    reply["categories"]
        .as_array()
        .expect("categories")
        .iter()
        .any(|category| {
            category["capabilities"]
                .as_array()
                .is_some_and(|names| names.iter().any(|name| name == path))
        })
}

#[tokio::test]
async fn a_capability_name_a_person_adds_reaches_the_catalogue_and_leaving_the_file_removes_it() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let overlay = tmp.path().join("capabilities.yaml");
    let _env = VocabularyFileGuard::set(&overlay);

    // ── 1. Absent, before the file exists ──
    assert_eq!(
        capability_overlay::install_and_report(),
        Ok(capability_overlay::Overlay::Absent),
        "a missing overlay is the normal case, and restores the embedded grammar"
    );
    let before = catalogue().await;
    assert!(
        !catalogue_has(&before, "sensing.pressure"),
        "the embedded grammar offered a name it does not carry: {before}"
    );
    // The category is real, and it is the *name* that is new — so the step above is about the line,
    // not about a category that would be refused for a different reason.
    assert!(
        catalogue_has(&before, "sensing.imu"),
        "the embedded grammar lost a name of its own: {before}"
    );

    // ── 2. Installed, and offered ──
    std::fs::write(&overlay, OVERLAY).expect("write the overlay");
    assert_eq!(
        capability_overlay::install_and_report(),
        Ok(capability_overlay::Overlay::Installed)
    );
    let after = catalogue().await;
    assert!(
        catalogue_has(&after, "sensing.pressure"),
        "the installed name did not reach the catalogue: {after}"
    );

    // ── 3. A deleted file means gone, not "last time's names" ──
    // The overlay is a file a person may remove, so installing an absent file has to restore the
    // floor — otherwise a name deleted from the file would survive in the running process and the
    // file would not be the whole story.
    std::fs::remove_file(&overlay).expect("delete the overlay");
    assert_eq!(
        capability_overlay::install_and_report(),
        Ok(capability_overlay::Overlay::Absent)
    );
    let deleted = catalogue().await;
    assert!(
        !catalogue_has(&deleted, "sensing.pressure"),
        "a deleted overlay left its name in force: {deleted}"
    );

    // ── 4. A file that change the structure ofs instead of adding is refused whole ──
    // `pressure` as a bare word is not a capability: a capability is presence *with its details*.
    // The refusal leaves the grammar exactly as it was — the floor, with the name absent.
    std::fs::write(&overlay, "categories:\n  sensing:\n    pressure: 3\n").expect("write");
    match capability_overlay::install_and_report() {
        Ok(capability_overlay::Overlay::Refused(refusals)) => assert!(
            refusals
                .iter()
                .any(|refusal| refusal.contains("sensing.pressure")),
            "the refusal does not name the line a person has to fix: {refusals:?}"
        ),
        other => panic!("a structure-less capability was accepted: {other:?}"),
    }
    let refused = catalogue().await;
    assert!(
        !catalogue_has(&refused, "sensing.pressure"),
        "a refused overlay was half-applied: {refused}"
    );
}
