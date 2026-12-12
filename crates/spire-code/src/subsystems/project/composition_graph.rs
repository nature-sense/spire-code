// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! **Graph-native composition** — re-exported from `spire-core`.
//!
//! The decomposition of an [`ApplicationSpec`] into a property graph, and its reconstruction back,
//! now lives once in [`spire_core::composition_graph`] — the ESP-facet superset
//! (`board`/`sdkconfig`/`type`/`every_ms`/`ble`) and the decision layer are single-sourced there, so
//! this module is the app-side path both crates speak. Its tests stay here because their fixtures
//! (`parse_spec` + `examples::PM25_METER`) belong to this crate's `application_spec`.

pub use spire_core::composition_graph::*;

// The retained tests spell a couple of app-model types in signatures and build design-record nodes
// with the shared `decision::prop` keys, so those names are drawn back in for the test build only.
#[cfg(test)]
use crate::build::application_spec::{ApplicationFramework, ApplicationSpec};
#[cfg(test)]
use super::decision;
#[cfg(test)]
use serde_json::json;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::application_spec::{examples, parse_spec};

    fn pm25() -> ApplicationSpec {
        parse_spec(examples::PM25_METER).expect("the PM2.5 example parses")
    }

    fn count(g: &CompositionGraph, subtype: &str) -> usize {
        g.nodes.iter().filter(|n| n.node_type == subtype).count()
    }

    fn edge_count(g: &CompositionGraph, predicate: &str) -> usize {
        g.edges.iter().filter(|e| e.predicate == predicate).count()
    }

    #[test]
    fn pm25_decomposes_into_the_expected_structure() {
        let g = decompose(&pm25());
        assert_eq!(
            g.nodes.len(),
            16,
            "anchor + board + 2 resources + 8 units + 4 messages"
        );
        assert_eq!(
            g.edges.len(),
            29,
            "16 containment + 3 USES + 5 SENDS_TO + 5 WIRED_TO"
        );
        assert_eq!(count(&g, node::ANCHOR), 1);
        assert_eq!(count(&g, node::BOARD), 1);
        assert_eq!(count(&g, node::RESOURCE), 2);
        assert_eq!(count(&g, node::COMPONENT), 3);
        assert_eq!(count(&g, node::ACTOR), 5);
        assert_eq!(count(&g, node::MESSAGE), 4, "Tick/Reading/Report/Gesture");
        assert_eq!(edge_count(&g, edge::HAS_BOARD), 1);
        assert_eq!(edge_count(&g, edge::HAS_UNIT), 8);
        assert_eq!(edge_count(&g, edge::HAS_MESSAGE), 5);
        // Resources hang off the anchor, not the board: a device the application adds is its own.
        assert_eq!(edge_count(&g, edge::HAS_RESOURCE), 2);
        assert!(g
            .edges
            .iter()
            .any(|e| e.predicate == edge::HAS_RESOURCE && e.from_name == ROOT));
        // The composition's own wiring is a traversable relationship.
        assert!(g.edges.iter().any(|e| e.predicate == edge::USES
            && e.from_name == "sampler"
            && e.to_name == "sps30"));
        assert!(g.edges.iter().any(|e| e.predicate == edge::SENDS_TO
            && e.from_name == "touch"
            && e.to_name == "sampler"));
        assert!(g.edges.iter().any(|e| e.predicate == edge::WIRED_TO
            && e.from_name == "sampler"
            && e.to_name == "air_quality"));
    }

    /// A design whose actor receives a **message-set**, for the graph tests.
    const SUPERVISED_TRIAGE: &str = r#"{
      "framework": "actors",
      "justification": "a supervisor that reacts to a reading, a command and a heartbeat",
      "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3" },
      "messages": [
        { "id": "supervision", "kinds": ["Reading", "Command", "Heartbeat"],
          "description": "everything the supervisor reacts to" }
      ],
      "units": [
        { "id": "sensor", "kind": "component", "role": "driver", "source": "stub", "bus": "i2c",
          "provides": "a reading" },
        { "id": "supervisor", "kind": "actor", "message": "supervision", "uses": ["sensor"],
          "state": "the last reading" },
        { "id": "view", "kind": "actor", "message": "Command", "sends_to": ["supervisor"] }
      ],
      "wiring": [ "supervisor -> view" ]
    }"#;

    /// A message-set is a node of its own — an inbox that takes several kinds — and it survives the graph.
    ///
    /// Its key is namespaced (`message_set.supervision`) rather than the bare id, because a set's id shares
    /// one C++ namespace with the bare message a `message` may name. A node's `name` is the graph's
    /// identity, so the two cannot be one word.
    #[test]
    fn a_message_set_is_a_node_of_its_own_and_roundtrips() {
        let spec = parse_spec(SUPERVISED_TRIAGE).expect("the message-set design parses");

        let g = decompose(&spec);
        assert_eq!(count(&g, node::MESSAGE_SET), 1);
        assert_eq!(edge_count(&g, edge::HAS_MESSAGE_SET), 1);
        // Off the anchor, like a resource: a set is the application's own naming, not any unit's.
        assert!(g.edges.iter().any(|e| {
            e.predicate == edge::HAS_MESSAGE_SET
                && e.from_name == ROOT
                && e.to_name == "message_set.supervision"
        }));

        let set_node = g
            .nodes
            .iter()
            .find(|n| n.node_type == node::MESSAGE_SET)
            .expect("the set node");
        assert_eq!(set_node.name, "message_set.supervision");
        assert_eq!(
            set_node
                .properties
                .iter()
                .find(|(key, _)| key == P_KINDS)
                .map(|(_, value)| value.as_array().expect("kinds is an array").len()),
            Some(3)
        );

        assert_eq!(reconstruct(&g).expect("reconstruct"), spec);
    }

    /// A design whose actor receives a **declared message type** — the structure stated, not left to the fill.
    const DECLARED_READING: &str = r#"{
      "framework": "actors",
      "justification": "a reading whose structure the design states rather than leaving to the fill",
      "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3" },
      "messages": [
        { "id": "Reading",
          "description": "One SPS30 sample, as the driver reported it.",
          "fields": [
            { "name": "pm_2_5", "type": "uint16", "description": "PM2.5 as a raw count" },
            { "name": "temperature", "type": "float" }
          ] }
      ],
      "units": [
        { "id": "sensor", "kind": "component", "role": "driver", "source": "stub", "bus": "i2c",
          "provides": "a reading" },
        { "id": "air_quality", "kind": "actor", "message": "Reading", "uses": ["sensor"],
          "state": "the last reading" },
        { "id": "view", "kind": "actor", "message": "Reading" }
      ],
      "wiring": [ "air_quality -> view" ]
    }"#;

    /// A **declared message type** travels as a node of its own with its fields, and comes back whole.
    ///
    /// The fields are the part of a declaration the graph could quietly lose: everything else about a
    /// declaration is a scalar or a list of names, and a round trip that dropped the members would give a
    /// project whose own record disagrees with the stub it generated.
    #[test]
    fn a_declared_message_travels_with_its_fields() {
        let spec = parse_spec(DECLARED_READING).expect("the declared-message design parses");

        let g = decompose(&spec);
        assert_eq!(count(&g, node::MESSAGE_SET), 1);
        assert!(g.edges.iter().any(|e| {
            e.predicate == edge::HAS_MESSAGE_SET
                && e.from_name == ROOT
                && e.to_name == "message_set.Reading"
        }));

        let node = g
            .nodes
            .iter()
            .find(|n| n.node_type == node::MESSAGE_SET)
            .expect("the declaration's node");
        let fields = prop(node, P_FIELDS)
            .and_then(|value| value.as_array())
            .expect("the fields are written as an array");
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0]["name"], "pm_2_5");
        assert_eq!(fields[0]["type"], "uint16");
        assert_eq!(fields[0]["description"], "PM2.5 as a raw count");
        // A type carries no kinds, and a set carries no fields: the two structures never share a node.
        assert_eq!(prop_list(node, P_KINDS), Vec::<String>::new());

        assert_eq!(reconstruct(&g).expect("reconstruct"), spec);
    }

    #[test]
    fn pm25_roundtrips_through_the_graph() {
        let spec = pm25();
        assert_eq!(reconstruct(&decompose(&spec)).expect("reconstruct"), spec);
    }

    #[test]
    fn the_ramen_composition_roundtrips_through_the_graph() {
        let spec = parse_spec(examples::INSECT_TRAP).expect("the insect-trap example parses");
        assert_eq!(reconstruct(&decompose(&spec)).expect("reconstruct"), spec);
    }

    #[test]
    fn facets_and_unit_annotations_survive_the_roundtrip() {
        let spec = parse_spec(
            r#"{
              "framework": "actors",
              "justification": "a battery-powered logger",
              "board": { "chip": "esp32c6", "bsp": "", "hal": "" },
              "resources": [ { "name": "sht20", "role": "sensing.temperature", "via": "library", "bus": "i2c", "address": "0x40" } ],
              "units": [
                { "id": "sht20", "kind": "component", "role": "driver", "source": "stub",
                  "bus": "i2c", "provides": "temperature" },
                { "id": "logger", "kind": "actor", "message": "Tick", "uses": ["sht20"],
                  "state": "the last sample", "sends_to": ["uplink"],
                  "sleeps": true, "wake": "timer@60s", "storage_role": "sink" },
                { "id": "uplink", "kind": "actor", "message": "Batch", "network_role": "uplink" }
              ],
              "wiring": [ "logger -> uplink" ],
              "power": { "budget_mah": 2000, "target_days": 30 },
              "storage": { "medium": "flash", "retention": "until_uploaded" },
              "network": { "transport": "wifi", "provision": "softap" },
              "security": { "requires": ["tls", "encrypted_nvs"] }
            }"#,
        )
        .expect("the facet example parses");

        let g = decompose(&spec);
        assert_eq!(count(&g, node::FACET), 4);
        for kind in ["power", "storage", "network", "security"] {
            assert!(
                g.nodes
                    .iter()
                    .any(|n| n.node_type == node::FACET && n.name == kind),
                "there is a '{kind}' facet node"
            );
        }
        assert_eq!(reconstruct(&g).expect("reconstruct"), spec);
    }

    /// **The resources layer survives the graph.** `reconstruct(decompose(spec)) == spec` is a hard
    /// property of this module, and the devices an application *declares* are part of its spec — a graph
    /// that dropped them would re-render `composition.spire` without the application's own hardware, and
    /// take the rule that a `uses` reaches a declared device with it.
    #[test]
    fn declared_resources_roundtrip_through_the_graph() {
        let spec = parse_spec(
            r#"{
              "framework": "actors",
              "justification": "a PM2.5 meter whose sensor the application adds",
              "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3", "hal": "m5unified" },
              "resources": [
                { "name": "display", "role": "media.display", "via": "board" },
                { "name": "pmu", "role": "power.pmu", "via": "board", "address": "0x34" },
                { "name": "sps30", "role": "sensing.particulate", "via": "library",
                  "bus": "grove.a", "address": "0x69" }
              ],
              "units": [
                { "id": "sps30", "kind": "component", "role": "driver", "source": "stub",
                  "bus": "i2c", "provides": "PM1/2.5/4/10 readings" },
                { "id": "sampler", "kind": "actor", "message": "Tick", "uses": ["sps30", "display"],
                  "state": "the last reading", "sends_to": ["uplink"] },
                { "id": "uplink", "kind": "actor", "message": "Batch", "state": "the last batch" }
              ],
              "wiring": [ "sampler -> uplink" ]
            }"#,
        )
        .expect("the resources example parses");

        let g = decompose(&spec);
        assert_eq!(count(&g, node::RESOURCE), 3);
        assert_eq!(edge_count(&g, edge::HAS_RESOURCE), 3);
        assert!(
            g.nodes
                .iter()
                .any(|n| n.node_type == node::RESOURCE && n.name == resource_node("sps30")),
            "a resource hangs off the anchor under a namespaced key, so a `uses` of a board part resolves"
        );
        // The two devices with no component of their own are reached through their resource nodes:
        // `display` is a board part, and the traversal has to land somewhere.
        assert!(
            g.edges.iter().any(|e| e.predicate == edge::USES
                && e.from_name == "sampler"
                && e.to_name == resource_node("display")),
            "a `uses` of a board part points at the part's node, not at a name nobody wrote"
        );
        // `sps30` is both a declared resource and the component that drives it. The unit wins — the same
        // order `validate` resolves a `uses` in — so the projection lands on the component, not on the
        // resource node next to it.
        assert!(
            g.edges.iter().any(|e| e.predicate == edge::USES
                && e.from_name == "sampler"
                && e.to_name == "sps30"),
            "a name that is a unit and a resource is the unit"
        );
        assert_eq!(reconstruct(&g).expect("reconstruct"), spec);
    }

    #[test]
    fn reconstruct_errors_on_a_missing_anchor() {
        let err = reconstruct(&CompositionGraph::default()).unwrap_err();
        assert!(err.contains("no composition anchor"));
    }

    fn pm25_record() -> DesignRecord {
        DesignRecord::now(&pm25(), DesignSource::Model, 1)
    }

    #[test]
    fn the_design_record_attaches_without_disturbing_the_composition() {
        let spec = pm25();
        let mut g = decompose(&spec);
        let record = DesignRecord::now(&spec, DesignSource::Answers, 3);
        attach_design_record(&mut g, &record);

        assert_eq!(
            count(&g, node::DESIGN_RECORD),
            1,
            "one record per composition"
        );
        assert!(
            g.edges
                .iter()
                .any(|e| e.predicate == edge::HAS_DESIGN_RECORD && e.from_name == ROOT),
            "the record hangs off the anchor"
        );

        // The point of attaching it to the *same* graph: the composition read back is untouched.
        assert_eq!(reconstruct(&g).expect("reconstruct"), spec);
        assert_eq!(
            reconstruct_design_record(&g).expect("the record reads back"),
            Some(record)
        );
    }

    #[test]
    fn every_design_source_round_trips_through_its_node() {
        for source in [
            DesignSource::Answers,
            DesignSource::CompositionFile,
            DesignSource::Model,
        ] {
            let spec = pm25();
            let mut g = decompose(&spec);
            let record = DesignRecord::now(&spec, source, 1);
            attach_design_record(&mut g, &record);
            let back = reconstruct_design_record(&g)
                .expect("the record reads back")
                .expect("there is a record");
            assert_eq!(
                back.decision.source,
                source,
                "{} did not round-trip",
                source.as_str()
            );
            // The mirrored framework/justification make the record read as one statement.
            assert_eq!(back.framework, spec.framework);
            assert_eq!(back.justification, spec.justification);
        }
    }

    #[test]
    fn the_door_a_scaffold_records_is_stated_or_read_off_the_tree() {
        // A caller that says which door its design came through is believed — including when the tree
        // also decided, because only the caller knows whether it read this project's own file.
        for stated in [
            DesignSource::Answers,
            DesignSource::CompositionFile,
            DesignSource::Model,
        ] {
            assert_eq!(
                DesignSource::accepted(Some(stated), false),
                Some(stated),
                "a stated door survives a tree that decided nothing"
            );
            assert_eq!(
                DesignSource::accepted(Some(stated), true),
                Some(stated),
                "and one that decided: the door is not recoverable from the spec"
            );
        }

        // Nothing stated, over a tree whose own `composition.spire` was the design that got written:
        // the file decided, which the leg knows because it dropped the caller's copy.
        assert_eq!(
            DesignSource::accepted(None, true),
            Some(DesignSource::CompositionFile),
            "a tree that decided is read off the tree"
        );

        // Nothing stated, over a tree that decided nothing: no record at all. The composition is still
        // stored; what is not invented is a door — `answers` and `model` are the reader's distinction.
        assert_eq!(
            DesignSource::accepted(None, false),
            None,
            "an unstated door is not guessed at"
        );
    }

    #[test]
    fn a_record_ratifies_the_composition_it_was_decided_from() {
        let spec = pm25();
        let record = DesignRecord::now(&spec, DesignSource::Answers, 1);

        assert!(record.ratifies(&spec));
        let fresh = freshness(Some(&record), &spec);
        assert_eq!(fresh, DesignFreshness::Current);
        assert!(fresh.is_current());
        assert!(fresh.is_recorded());
    }

    #[test]
    fn a_record_ratifies_a_reserialized_copy_of_the_same_design() {
        // The fingerprint is over the canonical JSON, so a second read of the same file — the ordinary
        // way a spec reaches this module — is the same design and must not read as stale.
        let text = crate::build::application_spec::examples::PM25_METER;
        let a = parse_spec(text).expect("parses");
        let b = parse_spec(text).expect("parses");
        assert_eq!(fingerprint(&a), fingerprint(&b));
        assert!(DesignRecord::now(&a, DesignSource::Model, 1).ratifies(&b));
    }

    #[test]
    fn no_record_is_absent_rather_than_stale() {
        let fresh = freshness(None, &pm25());
        assert_eq!(fresh, DesignFreshness::Absent);
        assert!(!fresh.is_current());
        assert!(
            !fresh.is_recorded(),
            "absent is 'no decision', not a stale one"
        );
    }

    #[test]
    fn editing_the_composition_makes_the_record_stale() {
        let spec = pm25();
        let record = pm25_record();

        // The supported way to change a design: edit it. One line is enough to invalidate the record,
        // which is the whole point — a reader must never be told the old decision still stands.
        let mut edited = spec.clone();
        edited.justification = "a second look at the same product".to_string();

        assert!(!record.ratifies(&edited));
        match freshness(Some(&record), &edited) {
            DesignFreshness::Stale { recorded, current } => {
                assert_eq!(
                    recorded, record.decision.fingerprint,
                    "the fingerprint it was decided from"
                );
                assert_eq!(current, fingerprint(&edited), "the one in the graph now");
                assert_ne!(recorded, current);
            }
            other => panic!("an edited composition must read as stale, got {other:?}"),
        }
        // …and the same record still ratifies the composition it *was* decided from, so staleness is
        // about the composition and not about the record having gone off on its own.
        assert!(record.ratifies(&spec));
    }

    #[test]
    fn the_fingerprint_is_order_exact_and_framework_sensitive() {
        let spec = pm25();

        let mut reordered = spec.clone();
        reordered.units.swap(0, 1);
        assert_ne!(
            fingerprint(&spec),
            fingerprint(&reordered),
            "the order of the units is part of the design"
        );

        let mut other_framework = spec.clone();
        other_framework.framework = ApplicationFramework::Ramen;
        assert_ne!(
            fingerprint(&spec),
            fingerprint(&other_framework),
            "the framework is the first thing a design decides"
        );

        assert_eq!(fingerprint(&spec), fingerprint(&spec.clone()));
    }

    #[test]
    fn a_broken_design_record_is_refused_rather_than_read_as_no_record() {
        // A composition carries no record until a design is decided — that is `Ok(None)`, not an error.
        assert_eq!(
            reconstruct_design_record(&decompose(&pm25())),
            Ok(None),
            "an undecided composition has no record"
        );

        let mut g = CompositionGraph::default();
        g.nodes.push(
            CompositionNode::new(node::DESIGN_RECORD, DESIGN_RECORD_NAME)
                .with(P_FRAMEWORK, json!("actors"))
                .with(decision::prop::SOURCE_KIND, json!("model"))
                .with(decision::prop::DECIDED_AT, json!("2026-10-01T00:00:00Z")),
        );
        let err = reconstruct_design_record(&g).unwrap_err();
        assert!(err.contains("fingerprint"), "{err}");

        // A source the tool does not know is a refusal too, never a pass-through: an unreadable
        // provenance is worse than none, because a reader trusts it.
        g.nodes[0] = CompositionNode::new(node::DESIGN_RECORD, DESIGN_RECORD_NAME)
            .with(P_FRAMEWORK, json!("actors"))
            .with(decision::prop::SOURCE_KIND, json!("vibes"))
            .with(decision::prop::DECIDED_AT, json!("2026-10-01T00:00:00Z"))
            .with(decision::prop::FINGERPRINT, json!("deadbeefdeadbeef"));
        let err = reconstruct_design_record(&g).unwrap_err();
        assert!(err.contains("vibes"), "{err}");
    }
}
