// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2026 NatureSense

//! The **application spec** — what an application *is*, decided before any of it is written.
//!
//! An application is not assembled out of parts whose structure somebody already knows. It is a
//! **composition**: a few units of work — drivers and pure algorithms, which are framework-agnostic —
//! arranged into loops, messages and wiring, which is the application's own. Deciding that
//! arrangement is the **composition**, and this module is its artifact: a typed spec a person writes
//! and a tool can *check*, because an arrangement nobody checks is an arrangement nobody can review.
//! Its sibling here is the **design brief** ([`DesignBrief`]) — a description read into capabilities
//! and units, one step earlier and deliberately smaller.
//!
//! # Why a spec and not a paragraph
//!
//! A paragraph cannot be reviewed — "read the SPS30 on a timer and show the average" is silent about
//! who owns the timer, what the average is computed over, and which pins the sensor is on. A spec
//! names every one of those, and each answer is either right or wrong:
//!
//! * **units** — a `component` (a driver on a bus, or a pure library), an `actor` (a `Message` and the
//!   state behind it), or a ramen `stage` (a pair of ports);
//! * **wiring** — which unit talks to which, stated rather than implied;
//! * **resources** — the devices the application declares it composes against, each with the
//!   capability — or capabilities — it *is*, how it is reached (a part of the board, or a driver
//!   this project has, writes, or depends on), and the pins, buses and addresses it sits on, which
//!   belong to the **application** and never to a component (the rule the whole component library
//!   rests on);
//! * the **board** itself, and the **framework** the above is written for.
//!
//! That is the review: a person reads that `sps30` is a driver, `air_quality` wraps `moving_average`,
//! and `view` renders — and can say "yes" or "no" in ten seconds, without reading a line of generated
//! code.
//!
//! # The framework comes first, and it is derived rather than guessed
//!
//! The framework structures everything downstream — the `main/` template, the decomposition idiom, the
//! prompts — so it is decided before the decomposition. It is best **derived from the description and
//! confirmed**, not picked blind, because the structure of the decomposition *is* the framework:
//!
//! * **human timescale, interactive, command/event-driven → [`ApplicationFramework::Actors`]** — a
//!   touch screen, a menu, a reading that updates once a second, a device that reacts to commands and
//!   timers while holding state;
//! * **machine timescale, high-rate data flowing through stages → [`ApplicationFramework::Ramen`]** —
//!   video frames, kHz samples, an inference pipeline, where a value is *moved and transformed*
//!   rather than *waited on*.
//!
//! A *stream* is a component's job either way — a Klipper status channel and a sensor bus are both
//! drivers — so what decides the framework is whether the application **reacts** to the data or
//! **pumps** it through stages. The framework is stated in the composition a person writes, and the
//! rule is kept here because [`validate`] is what holds a composition to it.
//!
//! # What validation can and cannot promise
//!
//! [`validate`] checks eight things, each one a failure that would otherwise reach the compiler or a
//! board: no mixed frameworks, a message for every actor, every edge resolving, components that are
//! framework-agnostic, every driver declared as a **resource** of its own name (where its bus and
//! address live), nothing invented-and-unused, a **declared resource** behind every device a unit
//! reaches, and **exactly one owner** for each such resource — a device is held in one actor's state,
//! and every other actor messages that owner.
//!
//! What it deliberately does **not** promise is the type-level half — that a message is trivially
//! copyable and default-constructible. A spec names a message; whether that name is a type the
//! mailbox can hold is not a spec's business, and the gate for it is the compile: `spire::Actor`'s
//! `static_assert`s and the `actors` component's host test, which runs on this machine.

pub use spire_core::app_model::application::*;

/// The **worked examples** — the decompositions that pin the schema, in the two frameworks.
///
/// They are public because they are documentation as much as fixtures: the schema is easiest to
/// understand by reading an application that passed it, and a *change* to a rule that breaks one of
/// these is a change to the design of both real applications. The tests in this module and the
/// creation flow's tests both use them, so there is exactly one copy of each.
pub mod examples {
    /// **The first application**: a PM2.5 meter on an M5Stack CoreS3, with a custom module carrying an
    /// SPS30 (particulates) and a GY213V/SHT20 (temperature and humidity), a battery block and a touch
    /// screen.
    ///
    /// It is the canonical *actors* decomposition, and the reason is the one the rule names: a touch
    /// screen, a reading a second, a battery gauge. `sps30` is a driver the library does not have (a
    /// stub to write), `moving_average` is one it does, and `air_quality` is the few lines that wrap it
    /// — which is exactly what "an actor is the application's composition" means.
    pub const PM25_METER: &str = r#"
    {
      "framework": "actors",
      "justification": "a touch UI, a reading a second and a battery gauge — interactive, human timescale",
      "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3", "hal": "m5unified" },
      "resources": [
        { "name": "sps30", "role": "sensing.particulate", "via": "library",
          "bus": "i2c", "address": "0x69" },
        { "name": "sht20", "role": "sensing.temperature", "via": "library",
          "bus": "i2c", "address": "0x40" }
      ],
      "units": [
        { "id": "sps30", "kind": "component", "role": "driver", "source": "stub",
          "provides": "PM1/2.5/4/10 readings", "bus": "i2c" },
        { "id": "sht20", "kind": "component", "role": "driver", "source": "stub",
          "provides": "temperature and humidity", "bus": "i2c" },
        { "id": "moving_average", "kind": "component", "role": "library", "source": "existing",
          "provides": "a rolling window" },
        { "id": "sampler", "kind": "actor", "message": "Tick", "state": "reads both sensors",
          "uses": ["sps30", "sht20"], "sends_to": ["air_quality"] },
        { "id": "air_quality", "kind": "actor", "message": "Reading", "state": "the rolling average",
          "uses": ["moving_average"], "sends_to": ["view"] },
        { "id": "view", "kind": "actor", "message": "Report", "state": "the LVGL screen",
          "sends_to": [] },
        { "id": "touch", "kind": "actor", "message": "Gesture", "state": "menu and calibration",
          "sends_to": ["view", "sampler"] },
        { "id": "power", "kind": "actor", "message": "Tick", "state": "the battery gauge",
          "sends_to": ["view"] }
      ],
      "wiring": [
        "sampler -> air_quality", "air_quality -> view", "touch -> view",
        "touch -> sampler", "power -> view"
      ]
    }
    "#;

    /// **The third application**: an AI insect trap on an ESP32-P4-NANO — **a video/AI pipeline only**:
    /// a camera, a YOLOv8n detector through ESP-DL, the stages between them, and a last one that
    /// **saves an image** of each detection. There is no actuator and no GPIO: the pipeline's product is
    /// a stored image, not a pin going high.
    ///
    /// It is the canonical *ramen* decomposition: frames flow through stages at machine rate, and the
    /// chain is a DAG. Note the two ends — `capture` has only `pushes` because a frame pump reads a
    /// device rather than being handed a value, and `save_image` has only `pulls` because the verdicts
    /// are where the flow ends.
    ///
    /// **The camera is the board's**, and that is why it is not written down: the BSP carries the
    /// MIPI-CSI camera along with the pins, the display and the dependency set, so by the board
    /// paragraph's own rule it is *neither a unit nor a declared resource* — `capture` reads it
    /// through the board. Which leaves `esp_dl` as the application's only unit.
    ///
    /// And it is the canonical **`published`** component: `esp_dl` is not written here at all — the
    /// runtime is Espressif's, and the application *depends on* it (`espressif/esp-dl`), which the
    /// scaffold writes into `main/idf_component.yml` rather than stubbing. So there is **no `stub` at
    /// all**: a video/AI pipeline's own code is its stages, which are the application's.
    pub const INSECT_TRAP: &str = r#"
    {
      "framework": "ramen",
      "justification": "camera frames flow through a detection pipeline at machine rate",
      "board": { "chip": "esp32p4", "bsp": "waveshare/esp32_p4_nano", "hal": "bsp" },
      "units": [
        { "id": "esp_dl", "kind": "component", "role": "library", "source": "published",
          "registry": "espressif/esp-dl", "provides": "the YOLOv8n inference runtime" },
        { "id": "capture", "kind": "stage", "pushes": "frames" },
        { "id": "preprocess", "kind": "stage", "pulls": "frames", "pushes": "tensors" },
        { "id": "detector", "kind": "stage", "uses": ["esp_dl"], "pulls": "tensors", "pushes": "detections" },
        { "id": "classifier", "kind": "stage", "pulls": "detections", "pushes": "verdicts" },
        { "id": "save_image", "kind": "stage", "pulls": "verdicts" }
      ],
      "wiring": [
        "capture -> preprocess", "preprocess -> detector",
        "detector -> classifier", "classifier -> save_image"
      ]
    }
    "#;
    /// **The PM2.5 meter's brief**: the same application as [`PM25_METER`], read out of the description
    /// *before* the board and the decomposition are chosen. It names the capabilities the application
    /// needs, the units it expects, and the description **read against each of the six points** — five
    /// answered by the text (`said`), the sixth decided by the model (`decided`), and **no forks**,
    /// because nothing in this description leaves a decision that would change what the application is
    /// given. It never names a board, a resource or a wiring edge, which is exactly the line the brief is
    /// drawn along.
    ///
    /// [`LOGGER_BRIEF`] is its counterpart: the same structure with one genuine decision left open, which is
    /// what a `forks` entry is for.
    pub const PM25_BRIEF: &str = r#"
    {
      "summary": "A PM2.5 meter with a touch screen: it samples particulate, temperature and humidity, shows the reading and a rolling average, and reports the battery.",
      "framework": "actors",
      "requires": ["sensing.particulate", "sensing.temperature", "sensing.humidity", "media.display", "media.touch", "power.battery"],
      "suggests": ["sampler", "air_quality", "view", "touch", "power"],
      "points": [
        { "point": "purpose",   "said": "reads particulate, temperature and humidity and shows them on a touch screen" },
        { "point": "senses",    "said": "particulate, temperature and humidity, about once a second" },
        { "point": "acts_on",   "said": "the display, and the touch screen it is driven by" },
        { "point": "reacts_to", "said": "a periodic tick, and a tap on the screen" },
        { "point": "timing",    "said": "a reading a second on one side, a human-rate UI on the other" },
        { "point": "missing",   "said": "", "decided": "a screen that says the reading is unavailable, keeping the last value" }
      ]
    }
    "#;

    /// **The data logger's brief**: a description that leaves one real decision open — **where the
    /// readings go** — so it is the structure a `forks` entry exists for. The two answers need different
    /// capabilities (`storage.sd` against `radio.wifi`) and different units, which is exactly the test a
    /// fork has to pass: if the answer would not change what the application is given, the brief decides
    /// it and says so in `decided` instead of offering it.
    ///
    /// Note what it does **not** do: it never asks the person anything in prose. The fork is two buttons,
    /// and picking one adds the paths that answer brings.
    pub const LOGGER_BRIEF: &str = r#"
    {
      "summary": "A temperature logger: it reads a sensor every minute and keeps the readings for later.",
      "framework": "actors",
      "requires": ["sensing.temperature"],
      "suggests": ["sampler"],
      "points": [
        { "point": "purpose",   "said": "reads a temperature every minute and keeps the readings" },
        { "point": "senses",    "said": "temperature, once a minute" },
        { "point": "acts_on",   "said": "", "decided": "a status LED, and the log itself" },
        { "point": "reacts_to", "said": "a periodic tick" },
        { "point": "timing",    "said": "one reading a minute, far below any UI rate" },
        { "point": "missing",   "said": "", "decided": "a missed read is skipped rather than queued" }
      ],
      "forks": [
        { "point": "purpose",
          "question": "Where do the readings go?",
          "choices": [
            { "label": "SD card", "requires": ["storage.sd"], "suggests": ["logger"] },
            { "label": "WiFi upload", "requires": ["radio.wifi"], "suggests": ["uploader"] }
          ] }
      ]
    }
    "#;
}

#[cfg(test)]
mod tests {
    use super::examples::{INSECT_TRAP, LOGGER_BRIEF, PM25_BRIEF, PM25_METER};
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    fn spec(json: &str) -> ApplicationSpec {
        parse_spec(json).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Every problem a fault produces, with the fault made by rewriting the working spec — so each
    /// negative case is one line, and the fixture it breaks stays visible.
    fn refusal(json: &str, from: &str, to: &str) -> Vec<String> {
        let broken = json.replace(from, to);
        assert_ne!(broken, json, "'{from}' is not in the fixture");
        validate(&spec(&broken)).expect_err("expected the spec to be refused")
    }

    fn refused(problems: &[String], needle: &str) {
        assert!(
            problems.iter().any(|p| p.contains(needle)),
            "no problem mentioned '{needle}': {problems:#?}"
        );
    }

    #[test]
    fn the_pm25_meter_decomposes_into_actors() {
        let spec = spec(PM25_METER);
        assert_eq!(spec.framework, ApplicationFramework::Actors);
        assert_eq!(spec.board.chip, "esp32s3");
        assert_eq!(spec.board.bsp, "m5stack_core_s3");
        assert_eq!(spec.board.hal, "m5unified");
        validate(&spec).expect("the canonical actors decomposition validates");

        // What a reviewer reads first: the two drivers the library does not have, the one it does, and
        // the actor that wraps it.
        let by_id = |id: &str| spec.units.iter().find(|u| u.id == id).expect(id);
        assert_eq!(by_id("sps30").role, Some(ComponentRole::Driver));
        assert_eq!(by_id("sps30").source, Some(UnitSource::Stub));
        assert_eq!(by_id("moving_average").role, Some(ComponentRole::Library));
        assert_eq!(by_id("moving_average").source, Some(UnitSource::Existing));
        assert_eq!(
            by_id("air_quality").uses,
            vec!["moving_average".to_string()]
        );
        assert_eq!(by_id("air_quality").message.as_deref(), Some("Reading"));
    }

    #[test]
    fn the_insect_trap_decomposes_into_stages() {
        let spec = spec(INSECT_TRAP);
        assert_eq!(spec.framework, ApplicationFramework::Ramen);
        validate(&spec).expect("the canonical ramen decomposition validates");

        let by_id = |id: &str| spec.units.iter().find(|u| u.id == id).expect(id);
        assert!(by_id("capture").pushes.is_some() && by_id("capture").pulls.is_none());
        assert!(by_id("save_image").pulls.is_some() && by_id("save_image").pushes.is_none());
        // The camera is the **board's** — the BSP carries it — so it is neither a unit nor a declared
        // resource, and the source stage names nothing: it reads the device through the board.
        assert!(by_id("capture").uses.is_empty());
        // The one unit is the published runtime, which the detector wraps.
        assert_eq!(spec.units.len(), 6);
        assert_eq!(by_id("detector").uses, vec!["esp_dl".to_string()]);
    }
    /// A design whose actor receives a **message-set**: a supervisor that reacts to three kinds of
    /// message. Everything else about it is ordinary, so each fault below is the one line it breaks.
    const SUPERVISED_TRIAGE: &str = r#"{
      "framework": "actors",
      "justification": "a supervisor that reacts to a reading, a command and a heartbeat",
      "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3" },
      "resources": [
        { "name": "sensor", "role": "sensing.temperature", "via": "library", "bus": "i2c" }
      ],
      "messages": [
        { "id": "supervision", "kinds": ["Reading", "Command", "Heartbeat"] }
      ],
      "units": [
        { "id": "sensor", "kind": "component", "role": "driver", "source": "stub", "bus": "i2c",
          "provides": "a reading" },
        { "id": "supervisor", "kind": "actor", "message": "supervision", "uses": ["sensor"],
          "state": "the last reading" },
        { "id": "view", "kind": "actor", "message": "Command" }
      ],
      "wiring": [ "supervisor -> view" ]
    }"#;

    #[test]
    fn a_message_set_is_the_several_kinds_one_actor_receives() {
        let spec = spec(SUPERVISED_TRIAGE);
        validate(&spec).expect("a set received by an actor validates");

        // The set is the id an actor's `message` speaks; its kinds are types of their own, so a kind a
        // second actor names on its own (`view` and `Command`) is one type, not two.
        assert_eq!(spec.messages.len(), 1);
        let set = spec.message_set("supervision").expect("the declared set");
        assert_eq!(
            set.kinds.iter().map(String::as_str).collect::<Vec<_>>(),
            vec!["Reading", "Command", "Heartbeat"]
        );
        assert!(spec.message_set("Command").is_none(), "a kind is not a set");
    }

    #[test]
    fn a_message_set_is_held_to_its_own_structure() {
        // One kind is not a set: `message: <kind>` says the same thing without a `std::variant`.
        refused(
            &refusal(
                SUPERVISED_TRIAGE,
                r#""kinds": ["Reading", "Command", "Heartbeat"]"#,
                r#""kinds": ["Reading"]"#,
            ),
            "names 1 kind(s)",
        );
        // Two entries that normalise to one name are one kind written twice.
        refused(
            &refusal(
                SUPERVISED_TRIAGE,
                r#""Reading", "Command""#,
                r#""Reading", "reading""#,
            ),
            "twice",
        );
        // A set no actor names states an inbox nothing receives — invented, like an unwired unit.
        refused(
            &refusal(
                SUPERVISED_TRIAGE,
                r#""message": "supervision""#,
                r#""message": "Reading""#,
            ),
            "named by no actor's `message`",
        );
    }

    #[test]
    fn a_message_set_cannot_be_named_for_a_type_the_design_declares() {
        // A set becomes `messages::Command`, a `std::variant` — and `Command` is also a `struct`, the
        // kind. One name cannot be both, so the set is the thing to rename.
        refused(
            &refusal(
                SUPERVISED_TRIAGE,
                r#""id": "supervision""#,
                r#""id": "Command""#,
            ),
            "one name cannot be both",
        );
        // Two sets sharing an id would make every `message` that names it ambiguous.
        refused(
            &refusal(
                SUPERVISED_TRIAGE,
                r#""messages": ["#,
                r#""messages": [ { "id": "supervision", "kinds": ["Halt", "Resume"] },"#,
            ),
            "declared twice",
        );
    }

    /// A design that **states a message's structure**: the reading an actor receives, declared with the fields
    /// that cross the edge. Everything else is the smallest thing that validates, so each fault below is
    /// the one line it breaks.
    const DECLARED_READING: &str = r#"{
      "framework": "actors",
      "justification": "a reading whose structure the design states rather than leaving to the fill",
      "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3" },
      "resources": [
        { "name": "sensor", "role": "sensing.particulate", "via": "library", "bus": "i2c" }
      ],
      "messages": [
        { "id": "Reading",
          "description": "One SPS30 sample, as the driver reported it.",
          "fields": [
            { "name": "pm_2_5", "type": "uint16", "description": "PM2.5 as a raw count" },
            { "name": "pm_10", "type": "uint16" },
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

    #[test]
    fn a_declared_message_states_the_fields_that_cross_the_edge() {
        let spec = spec(DECLARED_READING);
        validate(&spec).expect("a declared type two actors receive validates");

        // The declaration is read off the spec as the design wrote it: the fields in order, each `type`
        // the design's own words, each sentence the person's.
        let declared = spec.message_decl("Reading").expect("the declared type");
        assert_eq!(
            declared.description.as_deref(),
            Some("One SPS30 sample, as the driver reported it.")
        );
        assert_eq!(
            declared
                .fields
                .iter()
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>(),
            vec!["pm_2_5", "pm_10", "temperature"]
        );
        assert_eq!(declared.fields[0].r#type.as_deref(), Some("uint16"));
        assert_eq!(
            declared.fields[0].description.as_deref(),
            Some("PM2.5 as a raw count")
        );

        // A **type** is not a set: `message: Reading` means the bare type, so no `std::variant` of one
        // alternative is derived from it — and the sharing is what the block is for, one declaration named
        // by both actors.
        assert!(spec.message_set("Reading").is_none(), "a type is not a set");
        assert_eq!(
            spec.units
                .iter()
                .filter_map(|unit| unit.message.as_deref())
                .collect::<Vec<_>>(),
            vec!["Reading", "Reading"]
        );
    }

    #[test]
    fn a_declared_message_is_held_to_its_own_structure() {
        // A field's name becomes a member of the generated `struct`, so it has to be one name C++ takes —
        // and a bare identifier is the one thing about a field the schema can check.
        refused(
            &refusal(DECLARED_READING, r#""name": "pm_10""#, r#""name": "pm 10""#),
            "is not a name",
        );
        // Two fields that mean one member are one member written twice.
        refused(
            &refusal(
                DECLARED_READING,
                r#""name": "pm_10""#,
                r#""name": "pm_2_5""#,
            ),
            "twice",
        );
        // A declaration is a set or a type, never both: one id cannot be a `std::variant` and a `struct`.
        refused(
            &refusal(
                DECLARED_READING,
                r#""description": "One SPS30"#,
                r#""kinds": ["Tick", "Tock"], "description": "One SPS30"#,
            ),
            "both `kinds` and `fields`",
        );
        // A type nothing may be sent is invented, like a unit nobody wires: here the declared type is
        // renamed out from under both actors, whose `message` then names nothing the design states.
        refused(
            &refusal(
                DECLARED_READING,
                r#""id": "Reading","#,
                r#""id": "Sample","#,
            ),
            "declared and used by nothing",
        );
    }

    #[test]
    fn a_mixed_application_is_refused() {
        // An actor in a ramen application: the one thing "not yet" means.
        let problems = refusal(
            INSECT_TRAP,
            r#"{ "id": "esp_dl", "kind": "component""#,
            r#"{ "id": "watcher", "kind": "actor", "message": "Tick" },
        { "id": "esp_dl", "kind": "component""#,
        );
        refused(&problems, "one framework per application");
    }

    #[test]
    fn an_actor_without_a_message_is_refused() {
        let problems = refusal(PM25_METER, r#""message": "Reading", "#, "");
        refused(&problems, "is an actor with no message");
    }

    #[test]
    fn a_stage_with_no_ports_is_refused() {
        let problems = refusal(
            INSECT_TRAP,
            r#"{ "id": "preprocess", "kind": "stage", "pulls": "frames", "pushes": "tensors" }"#,
            r#"{ "id": "preprocess", "kind": "stage" }"#,
        );
        refused(&problems, "is a stage with no ports");
    }

    #[test]
    fn a_reference_to_nothing_is_refused() {
        let problems = refusal(
            PM25_METER,
            r#""air_quality -> view""#,
            r#""air_quality -> screen""#,
        );
        refused(&problems, "which is not a unit");
    }

    #[test]
    fn wiring_a_component_is_refused() {
        // The rule that keeps a component framework-agnostic: a driver is *used*, never wired.
        let problems = refusal(
            INSECT_TRAP,
            r#""classifier -> save_image""#,
            r#""classifier -> esp_dl""#,
        );
        refused(&problems, "which is a component");
    }

    #[test]
    fn a_dataflow_cycle_is_refused() {
        // A cycle in a *synchronous* dataflow is unbounded recursion on one stack, not a loop.
        let problems = refusal(
            INSECT_TRAP,
            r#""capture -> preprocess""#,
            r#""capture -> preprocess", "classifier -> capture""#,
        );
        refused(&problems, "the dataflow has a cycle");
    }

    /// **An actor cycle is a design, not a mistake.** `a_dataflow_cycle_is_refused` covers the `ramen`
    /// half; this is the other half, and it is what lets a legitimate mutual reference — a menu and the
    /// screen it drives — through `validate` rather than being refused as a DAG error. The framework
    /// resolves the pair by name through the registry, which only earns its place if the cycle is legal.
    #[test]
    fn an_actors_cycle_is_allowed() {
        let broken = PM25_METER.replace(
            r#""touch -> sampler""#,
            r#""touch -> sampler", "sampler -> touch""#,
        );
        assert_ne!(broken, PM25_METER, "the fixture has the edge to extend");
        validate(&spec(&broken)).expect("an actor cycle validates");
    }

    #[test]
    fn a_driver_without_a_bus_is_refused() {
        let problems = refusal(
            PM25_METER,
            r#""provides": "PM1/2.5/4/10 readings", "bus": "i2c""#,
            r#""provides": "PM1/2.5/4/10 readings""#,
        );
        refused(&problems, "is a driver with no bus");
    }

    #[test]
    fn a_library_with_a_bus_is_refused() {
        let problems = refusal(
            PM25_METER,
            r#""provides": "a rolling window" }"#,
            r#""provides": "a rolling window", "bus": "i2c" }"#,
        );
        refused(&problems, "is a library with a bus");
    }

    #[test]
    fn a_component_carrying_composition_is_refused() {
        let problems = refusal(
            PM25_METER,
            r#""provides": "PM1/2.5/4/10 readings", "bus": "i2c""#,
            r#""provides": "PM1/2.5/4/10 readings", "bus": "i2c", "message": "Tick""#,
        );
        refused(&problems, "carrying composition");
    }

    #[test]
    fn an_invented_unit_nobody_uses_is_refused() {
        // Dropping the `uses` leaves `moving_average` referenced by nothing at all.
        let problems = refusal(PM25_METER, r#""uses": ["moving_average"], "#, "");
        refused(&problems, "referenced by no wiring edge");
    }

    #[test]
    fn a_published_component_is_a_managed_dependency() {
        // The insect trap's `esp_dl` is the canonical case: a component nobody here writes, that the
        // application depends on by its registry name.
        let spec = spec(INSECT_TRAP);
        validate(&spec).expect("the trap validates with a published component");
        let esp_dl = spec
            .units
            .iter()
            .find(|unit| unit.id == "esp_dl")
            .expect("esp_dl");
        assert_eq!(esp_dl.source, Some(UnitSource::Published));
        assert_eq!(esp_dl.registry.as_deref(), Some("espressif/esp-dl"));
        assert_eq!(esp_dl.role, Some(ComponentRole::Library));
        // A published library names no bus — nothing is written from it.
        assert!(esp_dl.bus.is_none());
    }

    #[test]
    fn a_published_component_with_no_registry_name_is_refused() {
        let problems = refusal(INSECT_TRAP, r#""registry": "espressif/esp-dl", "#, "");
        refused(&problems, "is published but names no registry component");
    }

    #[test]
    fn a_local_source_carrying_a_registry_name_is_refused() {
        // A registry name on `stub`/`existing` would promise a dependency that is not one.
        let problems = refusal(
            PM25_METER,
            r#""provides": "a rolling window" }"#,
            r#""provides": "a rolling window", "registry": "espressif/esp-sps30" }"#,
        );
        refused(
            &problems,
            "carries a registry name but its source is not `published`",
        );
    }

    #[test]
    fn a_published_driver_needs_no_bus() {
        // Nothing is written from a published component, so the design is not asked for its bus — the
        // rule that a *written* driver must state one is about the protocol the scaffold generates.
        let mut published_driver = spec(INSECT_TRAP);
        for unit in &mut published_driver.units {
            if unit.id == "esp_dl" {
                unit.role = Some(ComponentRole::Driver);
                unit.bus = None;
            }
        }
        // A driver is declared as a resource of its own name — and a `published` one counts: it names
        // the registry component rather than a bus, which is why a published driver needs none.
        published_driver.resources.push(Resource {
            name: "esp_dl".to_string(),
            roles: vec!["compute.ml".to_string()],
            via: Some(ResourceVia::Published),
            bus: String::new(),
            address: String::new(),
        });
        validate(&published_driver).expect("a published driver with no bus validates");

        // The same component written here does need one: the contrast is the whole point of the rule.
        for unit in &mut published_driver.units {
            if unit.id == "esp_dl" {
                unit.source = Some(UnitSource::Stub);
                unit.registry = None;
            }
        }
        let problems =
            validate(&published_driver).expect_err("a stub driver with no bus is refused");
        refused(&problems, "is a driver with no bus");
    }

    #[test]
    fn a_framework_the_tool_does_not_know_is_refused_not_guessed() {
        let err = parse_spec(&PM25_METER.replace(r#""actors""#, r#""espp""#))
            .expect_err("an unknown framework is a refusal");
        assert!(err.contains("did not parse"), "{err}");
    }

    #[test]
    fn a_fenced_answer_parses() {
        // Models fence their JSON; a fence is a habit, not a different answer.
        let fenced = format!("```json\n{}\n```", PM25_METER.trim());
        validate(&spec(&fenced)).expect("a fenced spec validates like a bare one");
    }

    #[test]
    fn the_marker_line_is_what_a_cmakefile_states() {
        assert_eq!(
            ApplicationFramework::Actors.marker_line(),
            "set(SPIRE_APPLICATION_FRAMEWORK actors)"
        );
        assert_eq!(
            ApplicationFramework::Ramen.marker_line(),
            "set(SPIRE_APPLICATION_FRAMEWORK ramen)"
        );
    }

    #[test]
    fn a_board_needs_a_chip_and_a_bsp_when_it_has_one() {
        use serde_json::json;
        // The chip decides the target, so it is refused when absent — a guess at it is a build that fails
        // on hardware. The BSP is **not** required: the catalogue has one on one board in ten, and an
        // empty one means Spire generates its own backend, which is an answer rather than a gap.
        assert!(board_from_json(&json!({})).is_err(), "no chip");
        assert!(
            board_from_json(&json!({ "chip": "", "bsp": "m5stack_core_s3" })).is_err(),
            "a BSP is not a chip"
        );

        let chip_only =
            board_from_json(&json!({ "chip": "esp32s3" })).expect("a board with no BSP is a board");
        assert_eq!(
            chip_only.bsp, "",
            "and leaving the key out is that, not a parse failure"
        );

        let board = board_from_json(&json!({ "chip": "esp32s3", "bsp": "m5stack_core_s3" }))
            .expect("a chip and a BSP are enough");
        assert_eq!(board.bsp, "m5stack_core_s3");
        assert_eq!(board.hal, "", "a board abstraction is genuinely optional");

        let with_hal = board_from_json(&json!({
            "chip": "esp32s3", "bsp": "m5stack_core_s3", "hal": "m5unified"
        }))
        .expect("and naming one is fine");
        assert_eq!(with_hal.hal, "m5unified");
    }

    #[test]
    fn a_board_whose_names_are_not_names_is_refused() {
        use serde_json::json;

        // **The names are carried verbatim**: the chip routes the build, and the BSP becomes a
        // dependency *key* in the application's `main/idf_component.yml`. A trailing comma typed into the
        // board form is a manifest the component manager cannot resolve — a build that fails *before the
        // compiler*, which is how a live run's invented component APIs went unreported: the repair turn
        // was handed output with no `error:` line and answered, correctly and uselessly, that there was
        // nothing to repair.
        for (chip, bsp) in [
            ("esp32s3", "espressif/m5stack_core_s3,"),
            ("esp32s3", "m5stack core s3"),
            ("esp32s3", "m5stack/"),
            ("esp32s3", "/cores3"),
            ("esp32s3", "a/b/c"),
            ("esp32s3,", "espressif/m5stack_core_s3"),
        ] {
            let refused = board_from_json(&json!({ "chip": chip, "bsp": bsp }))
                .expect_err("a comma, a space or a stray slash is not a name");
            assert!(
                refused.contains("is not a component name")
                    || refused.contains("is not a chip name"),
                "{chip} / {bsp}: {refused}"
            );
        }

        // Both spellings of a real board are legitimate — the name its SDK writes, and the registry's —
        // so neither is refused. Refusing either would refuse a board.
        for bsp in ["m5stack_core_s3", "espressif/m5stack_core_s3"] {
            assert!(
                board_from_json(&json!({ "chip": "esp32s3", "bsp": bsp })).is_ok(),
                "{bsp} is a board"
            );
        }
        // And a well-formed name for a board that does not exist still passes: structure is not existence,
        // which is what a picker over the board catalogue would be for.
        assert!(board_from_json(&json!({ "chip": "esp32s3", "bsp": "m5stack/cores3" })).is_ok());
    }

    #[test]
    fn a_framework_name_is_pinned_or_refused_by_name() {
        assert_eq!(
            framework_from_name("actors"),
            Ok(ApplicationFramework::Actors)
        );
        assert_eq!(
            framework_from_name("ramen"),
            Ok(ApplicationFramework::Ramen)
        );

        // Not guessed at, and not silently defaulted: the name comes back in the refusal, because the
        // caller has to be able to see what it asked for.
        let err = framework_from_name("espp").expect_err("an unknown framework is a refusal");
        assert!(err.contains("espp"), "{err}");
        assert!(
            err.contains("actors, ramen"),
            "and it says what it does know: {err}"
        );
    }

    #[test]
    fn a_framework_is_read_back_from_the_application_that_states_it() {
        let stated = format!(
            "cmake_minimum_required(VERSION 3.16)\n{}\nproject(demo)\n",
            ApplicationFramework::Actors.marker_line()
        );
        assert_eq!(
            declared_framework(&stated),
            Ok(Some(ApplicationFramework::Actors))
        );

        // An application that says nothing is ordinary, not an error.
        assert_eq!(declared_framework("project(demo)\n"), Ok(None));

        // A *comment* is a note to a reader, not a choice — otherwise a comment would be load-bearing.
        assert_eq!(
            declared_framework("# set(SPIRE_APPLICATION_FRAMEWORK actors)\nproject(demo)\n"),
            Ok(None)
        );

        // A value this does not know is a wrong fact, said by the application's own file: refused by
        // name, so nobody silently runs a composition the file did not choose.
        let err = declared_framework("set(SPIRE_APPLICATION_FRAMEWORK espp)\n")
            .expect_err("an unknown framework is a refusal");
        assert!(err.contains("espp"), "{err}");
    }

    #[test]
    fn a_unit_declared_twice_is_refused() {
        // An id is what the wiring, `uses` and `sends_to` refer *by*, so two units
        // sharing one makes every one of those ambiguous — and `unit(id)` would answer with the first,
        // reading as though the second did not exist.
        let doubled = PM25_METER.replace(
            r#"{ "id": "view", "kind": "actor""#,
            r#"{ "id": "power", "kind": "actor", "message": "Tick" },
        { "id": "view", "kind": "actor""#,
        );
        let problems = validate(&spec(&doubled)).expect_err("refused");
        refused(&problems, "is declared twice");
    }

    #[test]
    fn a_design_is_reconciled_with_the_library_it_belongs_to() {
        let app_one = spec(PM25_METER);

        // An empty library: the two stubs are asked for, and `moving_average` — which the design says
        // the library *has* — is a disagreement rather than a silent addition. Nothing composing
        // appears: an actor is written into `main/`, not into the library.
        let empty = |_name: &str| false;
        let plan = component_plan(&app_one, empty);
        assert_eq!(
            plan.add
                .iter()
                .map(|stub| (stub.name.as_str(), stub.role, stub.bus.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                ("sps30", ComponentRole::Driver, Some("i2c")),
                ("sht20", ComponentRole::Driver, Some("i2c")),
            ]
        );
        assert_eq!(plan.problems.len(), 1);
        assert!(
            plan.problems[0].contains("already has 'moving_average' and it does not"),
            "{:?}",
            plan.problems
        );

        // A design that asks for a **library** component to be written names no bus, and gets one
        // entry with no bus at all — the difference the kind makes.
        let mut writing_the_library = app_one.clone();
        for unit in &mut writing_the_library.units {
            if unit.id == "moving_average" {
                unit.source = Some(UnitSource::Stub);
            }
        }
        let plan = component_plan(&writing_the_library, empty);
        assert_eq!(
            plan.add
                .iter()
                .map(|stub| (stub.name.as_str(), stub.role, stub.bus.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                ("sps30", ComponentRole::Driver, Some("i2c")),
                ("sht20", ComponentRole::Driver, Some("i2c")),
                ("moving_average", ComponentRole::Library, None),
            ]
        );
        assert!(plan.problems.is_empty());

        // Everything already there: nothing to do and nothing to disagree about, which is what makes
        // applying a design twice safe.
        let complete = |_name: &str| true;
        let plan = component_plan(&app_one, complete);
        assert!(plan.add.is_empty() && plan.problems.is_empty());
        assert_eq!(plan.present, vec!["sps30", "sht20", "moving_average"]);
    }

    #[test]
    fn a_published_component_is_a_plan_of_its_own() {
        // `published` is neither written into the library nor reported as "the library has it": it is a
        // managed dependency, and the plan carries the registry name so the scaffold can declare it.
        let trap = spec(INSECT_TRAP);
        let empty = |_name: &str| false;
        let plan = component_plan(&trap, empty);
        assert_eq!(
            plan.published
                .iter()
                .map(|dep| (dep.name.as_str(), dep.registry.as_str()))
                .collect::<Vec<_>>(),
            vec![("esp_dl", "espressif/esp-dl")]
        );
        assert!(
            plan.add.is_empty(),
            "a video/AI pipeline writes no component of its own: {:?}",
            plan.add
        );
        // The only unit is the published one, so there is nothing to disagree about either.
        assert!(
            plan.problems.is_empty(),
            "nothing disagrees: {:?}",
            plan.problems
        );

        // And when the library *does* have a component by that name, it is a conflict rather than a
        // dependency: a managed component and a local one cannot share one name.
        let collides = |name: &str| name == "esp_dl";
        let plan = component_plan(&trap, collides);
        assert!(plan.published.is_empty(), "{plan:?}");
        assert!(plan
            .problems
            .iter()
            .any(|problem| problem.contains("also has a component by that name")));
    }

    /// A fake LLM service: canned answers in order (the last one repeats), and the prompts it was
    /// asked.
    ///
    /// Not a mock of the transport — it is the closed `call` the brief is written against,
    /// which is what the injection is for: the repair path is tested by *answering badly once*, not by
    /// pretending to be an HTTP client.
    #[derive(Clone)]
    struct FakeLlm {
        answers: Arc<Mutex<VecDeque<Result<String, String>>>>,
        prompts: Arc<Mutex<Vec<String>>>,
    }

    impl FakeLlm {
        fn new(answers: Vec<Result<String, String>>) -> Self {
            Self {
                answers: Arc::new(Mutex::new(answers.into())),
                prompts: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn prompts(&self) -> Vec<String> {
            self.prompts.lock().unwrap().clone()
        }

        async fn call(&self, prompt: String) -> Result<String, String> {
            self.prompts.lock().unwrap().push(prompt);
            let mut answers = self.answers.lock().unwrap();
            if answers.len() > 1 {
                answers.pop_front().unwrap()
            } else {
                answers
                    .front()
                    .cloned()
                    .unwrap_or_else(|| Err("the fake LLM has no answer left".into()))
            }
        }
    }

    // --- the design brief: a description read before a board is chosen -----------------------------

    /// One run of the brief phase against a fake LLM, over the PM2.5 meter's description.
    fn brief_with(llm: &FakeLlm) -> Result<DesignBrief, String> {
        let llm = llm.clone();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(brief_application(
                "a PM2.5 meter with a touch screen",
                move |prompt| {
                    let llm = llm.clone();
                    async move { llm.call(prompt).await }
                },
            ))
    }

    #[test]
    fn a_valid_brief_is_read_without_repair() {
        let llm = FakeLlm::new(vec![Ok(PM25_BRIEF.to_string())]);
        let brief = brief_with(&llm).expect("a valid answer is the brief");

        assert_eq!(brief.framework, Some(ApplicationFramework::Actors));
        // The capabilities are the point: board-agnostic paths the vocabulary knows.
        assert!(brief.requires.contains(&"sensing.particulate".to_string()));
        assert_eq!(llm.prompts().len(), 1, "one round trip, no repair");

        // The reading: all six points, once each, and the one the description left open decided rather
        // than asked.
        assert_eq!(brief.points.len(), BRIEF_POINTS.len());
        for point in BRIEF_POINTS {
            assert!(
                brief.points.iter().any(|read| read.point == point.id),
                "the brief reads `{}`",
                point.id
            );
        }
        let decided: Vec<&str> = brief
            .points
            .iter()
            .filter(|read| !read.decided.is_empty())
            .map(|read| read.point.as_str())
            .collect();
        assert_eq!(
            decided,
            vec!["missing"],
            "the description said everything but what happens when something is missing, and that one is \
             decided rather than asked"
        );
        assert!(
            brief.forks.is_empty(),
            "and nothing here needs the person to pick"
        );
    }

    /// The other half of the structure: a description that leaves one real decision open comes back with a
    /// **fork** whose alternatives carry the capabilities they would add — and it is a valid brief as it
    /// stands, because a fork is an answer rather than a failure to answer.
    #[test]
    fn a_brief_with_a_fork_is_read_without_repair() {
        let llm = FakeLlm::new(vec![Ok(LOGGER_BRIEF.to_string())]);
        let brief = brief_with(&llm).expect("a valid answer is the brief");
        assert_eq!(llm.prompts().len(), 1, "one round trip, no repair");

        assert_eq!(
            brief.forks.len(),
            1,
            "one decision, and it is a pick: {brief:?}"
        );
        let fork = &brief.forks[0];
        assert_eq!(fork.point, "purpose");
        assert_eq!(fork.choices.len(), 2, "two named alternatives: {fork:?}");
        assert_eq!(
            fork.choices[0].requires,
            vec!["storage.sd".to_string()],
            "and each carries the capability it would add"
        );
        assert_eq!(fork.choices[1].requires, vec!["radio.wifi".to_string()]);

        // The reading is complete as well: six points, the two open ones decided rather than asked.
        assert_eq!(brief.points.len(), BRIEF_POINTS.len());
        assert_eq!(
            brief
                .points
                .iter()
                .filter(|read| !read.decided.is_empty())
                .count(),
            2,
            "the model decided what it could and left only the real either/or standing: {brief:?}"
        );
    }

    #[test]
    fn the_brief_request_asks_for_a_brief_and_not_a_board() {
        // The whole reason the brief exists: it decides *what the application has to do* and nothing
        // about the hardware. A prompt that named a board would move the board step onto step one.
        let request = brief_request("a PM2.5 meter with a touch screen");
        for question in [
            "what it does",
            "what it **senses**",
            "what it **acts on**",
            "what it **reacts to over time**",
            "**timing**",
            "when something is missing",
        ] {
            assert!(
                request.contains(question),
                "the brief request carries the six questions: missing {question}"
            );
        }
        assert!(
            request.contains("Do **not** name a board"),
            "and says the board is not the brief's to decide"
        );
        assert!(
            request.contains("capabilit"),
            "and names what `requires` is: capability paths"
        );
        // The six points are the code's list, not the model's invention: the request names each id,
        // because the id is what a `points` entry is keyed by and what `validate_brief` checks.
        for point in BRIEF_POINTS {
            assert!(
                request.contains(&format!("`{}`", point.id)),
                "the brief request names the point `{}`",
                point.id
            );
        }
    }

    #[test]
    fn the_brief_request_never_asks_for_a_hardware_fact() {
        // The failure this rule exists for: given a description that names a part but no address, the
        // model asked the person for the I²C address. That answer comes from the board and
        // device-facts stores at a later step, so the brief is told, in as many words, not to ask.
        let request = brief_request("a PM2.5 meter with a touch screen");
        assert!(
            request.contains("never ask the person for an I²C address"),
            "the brief request refuses to ask for an address:\n{request}"
        );
        assert!(
            request.contains("a device is named rather than addressed"),
            "and says why: a device is named, not addressed:\n{request}"
        );
        assert!(
            request.contains("hardware fact"),
            "and names the class: a hardware fact is never a fork:\n{request}"
        );
    }

    #[test]
    fn the_brief_request_never_asks_for_an_appearance() {
        // The next failure after the hardware one, and the same structure: given a description that names a
        // screen, the model asked the person how the UI should look and which icons to use. A look is
        // the model's to propose, not a requirement to extract, so the brief is told to decide it.
        let request = brief_request("a PM2.5 meter with a touch screen");
        assert!(
            request.contains("never about appearance"),
            "the brief request names appearance as never a fork:\n{request}"
        );
        assert!(
            request.contains("yours to propose"),
            "and says the look is the model's to propose:\n{request}"
        );
        for requirement in ["how many screens", "never a fork"] {
            assert!(
                request.contains(requirement),
                "and keeps the display's function the model's to decide, and appearance out of \
                 `forks`: missing {requirement:?}:\n{request}"
            );
        }
    }

    #[test]
    fn the_brief_request_names_the_vocabulary_exactly() {
        // The failure this fixes: a model asked only for "capabilities" guessed `storage.sdcard` and
        // `time.rtc` when the vocabulary spells them `storage.sd` and `timekeeping.rtc`. Naming the exact
        // paths is what lets a brief pick one instead of paraphrasing it.
        let request = brief_request("a data logger on an SD card with a real-time clock");
        for path in ["storage.sd", "timekeeping.rtc", "sensing.temperature"] {
            assert!(
                request.contains(path),
                "the brief request names the vocabulary, including {path}:\n{request}"
            );
        }
        assert!(
            request.contains("## The capability vocabulary"),
            "and calls it out as the list to choose from:\n{request}"
        );
    }

    #[test]
    fn the_brief_request_asks_for_a_reading_and_not_an_interview() {
        // The failure this fixes, measured live: told to *report* gaps, the model asked 0, then 1, then 3,
        // then 6, then 10 questions about one unchanged description — a count nobody can reproduce,
        // because "how much did this leave open" is a judgement and not a fact. The request no longer asks
        // for that judgement: it asks for **a reading of all six points**, with a decision wherever the
        // description is silent, so the person edits the decision instead of answering the question.
        let request = brief_request("a PM2.5 meter with a touch screen");
        for phrase in [
            "answer every one",
            "a brief is a reading, not an interview",
            "Never hand the person a question",
            "You draft; they edit your",
            "decide the point",
        ] {
            assert!(
                request.contains(phrase),
                "the brief request asks for a reading, missing {phrase:?}:\n{request}"
            );
        }

        // And the one question that survives is bounded and countable, from the same constant
        // `validate_brief` checks: a fork is a pick between named alternatives that carry what they add.
        let ceiling = format!("At most {BRIEF_FORK_CEILING}");
        assert!(
            request.contains(&ceiling),
            "the brief request states the fork ceiling as a number ({ceiling}):\n{request}"
        );
        for phrase in ["pick, not a question", "never a fork", "carries the"] {
            assert!(
                request.contains(phrase),
                "and says what a fork is and is not, missing {phrase:?}:\n{request}"
            );
        }

        // Nothing in the request offers the old structure: no `gaps` key, and so no count for a person to
        // read as a score.
        assert!(
            !request.contains("\"gaps\""),
            "the request no longer offers `gaps` as a field:\n{request}"
        );
    }

    #[test]
    fn the_forks_a_brief_may_hand_back_are_capped() {
        // A fork is the one question left in a brief, so it keeps to the request's own number, from the
        // same constant: a brief handing back five has not read the text, it has interviewed the person.
        let fork = |n: usize| BriefFork {
            point: "purpose".to_string(),
            question: format!("decision {n}"),
            choices: vec![
                BriefChoice {
                    label: "one".to_string(),
                    suggests: vec![format!("unit_{n}_one")],
                    ..BriefChoice::default()
                },
                BriefChoice {
                    label: "the other".to_string(),
                    suggests: vec![format!("unit_{n}_other")],
                    ..BriefChoice::default()
                },
            ],
        };
        let over: Vec<BriefFork> = (1..=BRIEF_FORK_CEILING + 1).map(fork).collect();
        let problems = validate_brief(&DesignBrief {
            forks: over,
            ..DesignBrief::default()
        })
        .expect_err("more forks than the ceiling allows");
        assert_eq!(problems.len(), 1, "one problem, named once: {problems:?}");
        assert!(
            problems[0].contains(&format!("has {} entries", BRIEF_FORK_CEILING + 1)),
            "the problem says how many came back: {:?}",
            problems[0]
        );
        assert!(
            problems[0].contains(&format!("at most {BRIEF_FORK_CEILING}")),
            "and what the ceiling is: {:?}",
            problems[0]
        );

        // At the ceiling is fine.
        let at: Vec<BriefFork> = (1..=BRIEF_FORK_CEILING).map(fork).collect();
        assert!(
            validate_brief(&DesignBrief {
                forks: at,
                ..DesignBrief::default()
            })
            .is_ok(),
            "a fork per real decision is allowed"
        );
    }

    #[test]
    fn a_brief_that_asks_too_much_is_repaired_into_a_reading() {
        // What the repair is *for*: the person never sees the brief that asked three questions, and the
        // questions are not silently dropped either — the model is told what a fork is for and asked
        // again, so what reaches the screen is the model's own reading with the one decision it could not
        // settle on its own.
        let interviewing = r#"
        {
          "summary": "a temperature logger",
          "requires": ["sensing.temperature"],
          "forks": [
            { "point": "purpose", "question": "SD card or WiFi?", "choices": [
                { "label": "SD card", "requires": ["storage.sd"] },
                { "label": "WiFi", "requires": ["radio.wifi"] } ] },
            { "point": "senses", "question": "how often?", "choices": [
                { "label": "every minute", "suggests": ["fast_sampler"] },
                { "label": "every hour", "suggests": ["slow_sampler"] } ] },
            { "point": "acts_on", "question": "LED or buzzer?", "choices": [
                { "label": "LED", "suggests": ["led"] },
                { "label": "buzzer", "suggests": ["buzzer"] } ] }
          ]
        }
        "#;
        let llm = FakeLlm::new(vec![
            Ok(interviewing.to_string()),
            Ok(LOGGER_BRIEF.to_string()),
        ]);
        let brief = brief_with(&llm).expect("the repaired answer is the brief");

        let prompts = llm.prompts();
        assert_eq!(prompts.len(), 2, "the answer was repaired once");
        assert!(
            prompts[1].contains("`forks` has 3 entries"),
            "the repair turn names the count:\n{}",
            prompts[1]
        );
        assert!(
            prompts[1].contains("a fork is kept for a decision that changes"),
            "and says what a fork is for, so the model decides the rest:\n{}",
            prompts[1]
        );
        assert_eq!(
            brief.forks.len(),
            1,
            "the person is handed the repaired brief, not three choices: {:?}",
            brief.forks
        );
    }

    #[test]
    fn a_brief_that_names_a_point_nobody_knows_is_a_problem() {
        // The ids are the code's, not the model's. An invented one (`purpose2`) is a reading no row on
        // screen can show, and a repeated one is two answers to one point with nothing to say which the
        // design used — both invisible to the person looking at the card, which is why both are checked.
        let read = |point: &str| BriefPointRead {
            point: point.to_string(),
            said: format!("what the description says about {point}"),
            ..BriefPointRead::default()
        };
        let problems = validate_brief(&DesignBrief {
            points: vec![read("purpose2")],
            ..DesignBrief::default()
        })
        .expect_err("an id nobody knows");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("purpose2"), "{:?}", problems[0]);
        assert!(
            problems[0].contains("`missing`"),
            "the refusal names the six ids rather than only refusing: {:?}",
            problems[0]
        );

        let problems = validate_brief(&DesignBrief {
            points: vec![read("timing"), read("timing")],
            ..DesignBrief::default()
        })
        .expect_err("one point read twice");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("twice"), "{:?}", problems[0]);

        // A point listed with nothing read and nothing decided is a point claimed, not read.
        let problems = validate_brief(&DesignBrief {
            points: vec![BriefPointRead {
                point: "senses".to_string(),
                ..BriefPointRead::default()
            }],
            ..DesignBrief::default()
        })
        .expect_err("a blank reading");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("has read nothing"),
            "{:?}",
            problems[0]
        );

        // The six, read, are fine.
        let all: Vec<BriefPointRead> = BRIEF_POINTS.iter().map(|point| read(point.id)).collect();
        assert!(
            validate_brief(&DesignBrief {
                points: all,
                ..DesignBrief::default()
            })
            .is_ok(),
            "six points, once each"
        );

        // A point the model left out is **not** a problem: it is a blank row under a label the person can
        // read, and a check a person can perform by looking is not the code's to perform.
        assert!(
            validate_brief(&DesignBrief {
                points: vec![read("purpose")],
                ..DesignBrief::default()
            })
            .is_ok(),
            "an unread point is visible on screen, not a dead step"
        );
    }

    #[test]
    fn a_fork_that_offers_one_answer_or_two_identical_ones_is_a_problem() {
        // A fork is answerable because its alternatives bring different things. One choice is not a
        // choice, and two choices that add the same capabilities change nothing whichever is picked —
        // both are forks that would sit on screen as a decision with no decision in it.
        let one = BriefFork {
            point: "purpose".to_string(),
            question: "where do the readings go?".to_string(),
            choices: vec![BriefChoice {
                label: "SD card".to_string(),
                requires: vec!["storage.sd".to_string()],
                ..BriefChoice::default()
            }],
        };
        let problems = validate_brief(&DesignBrief {
            forks: vec![one],
            ..DesignBrief::default()
        })
        .expect_err("one choice is not a choice");
        assert_eq!(
            problems.len(),
            2,
            "no second alternative, and nothing for it to differ from: {problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("at least two")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("same capabilities")),
            "{problems:?}"
        );

        let identical = BriefFork {
            point: "purpose".to_string(),
            question: "where do the readings go?".to_string(),
            choices: vec![
                BriefChoice {
                    label: "SD card".to_string(),
                    requires: vec!["storage.sd".to_string()],
                    suggests: vec!["logger".to_string()],
                },
                BriefChoice {
                    label: "on the card".to_string(),
                    requires: vec!["storage.sd".to_string()],
                    suggests: vec!["logger".to_string()],
                },
            ],
        };
        let problems = validate_brief(&DesignBrief {
            forks: vec![identical.clone()],
            ..DesignBrief::default()
        })
        .expect_err("two answers that change nothing");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("change nothing"), "{:?}", problems[0]);

        // A capability a choice names is checked exactly as the brief's own are: a misspelling inside a
        // fork is the same mistake, and it is just as invisible on a button.
        let spelled_wrong = BriefFork {
            choices: vec![
                BriefChoice {
                    label: "SD card".to_string(),
                    requires: vec!["storage.sdcard".to_string()],
                    ..BriefChoice::default()
                },
                BriefChoice {
                    label: "WiFi".to_string(),
                    requires: vec!["radio.wifi".to_string()],
                    ..BriefChoice::default()
                },
            ],
            ..identical.clone()
        };
        let problems = validate_brief(&DesignBrief {
            forks: vec![spelled_wrong],
            ..DesignBrief::default()
        })
        .expect_err("a misspelled path inside a choice");
        assert!(
            problems.iter().any(|p| p.contains("storage.sdcard")),
            "{problems:?}"
        );

        // And the real one is fine: two answers that bring two different capabilities.
        let real = validate_brief(&DesignBrief {
            forks: vec![BriefFork {
                choices: vec![
                    BriefChoice {
                        label: "SD card".to_string(),
                        requires: vec!["storage.sd".to_string()],
                        suggests: vec!["logger".to_string()],
                    },
                    BriefChoice {
                        label: "WiFi upload".to_string(),
                        requires: vec!["radio.wifi".to_string()],
                        suggests: vec!["uploader".to_string()],
                    },
                ],
                ..identical
            }],
            ..DesignBrief::default()
        });
        assert!(real.is_ok(), "{real:?}");
    }

    #[test]
    fn the_brief_request_asks_for_a_unit_for_each_thing_it_acts_on() {
        // The failure this fixes: a PM2.5 meter with a touch screen was read as units for the sensing
        // side only (`sampler`, `air_quality`), so the actor step opened with nothing that manages the
        // display or the touch — half the application, undesigned until the person noticed by hand. The
        // brief is told to suggest one unit for each thing the application senses *and* each thing it
        // acts on, so the decomposition arrives complete enough to only correct.
        let request = brief_request("a PM2.5 meter with a touch screen");
        for phrase in [
            "each thing it acts on",
            "(`view`)",
            "(`touch`)",
            "undesigned",
        ] {
            assert!(
                request.contains(phrase),
                "the brief request asks for a unit per thing it acts on, missing {phrase:?}:\n{request}"
            );
        }
    }

    #[test]
    fn a_brief_that_names_a_capability_nobody_knows_is_repaired() {
        // A misspelled capability is the failure the brief phase can catch: an unknown path is a typo,
        // not a new capability, so it is fixed in a repair round rather than reaching the person.
        let broken = PM25_BRIEF.replace("sensing.particulate", "sensing.particle");
        let llm = FakeLlm::new(vec![Ok(broken), Ok(PM25_BRIEF.to_string())]);
        let brief = brief_with(&llm).expect("the repaired answer is the brief");

        assert_eq!(brief.framework, Some(ApplicationFramework::Actors));
        let prompts = llm.prompts();
        assert_eq!(prompts.len(), 2, "the answer was repaired once");
        assert!(
            prompts[1].contains("sensing.particle"),
            "the repair turn names the bad path:\n{}",
            prompts[1]
        );
    }

    #[test]
    fn a_brief_with_no_framework_is_still_a_brief() {
        // A description too thin to place on either side of the rule is an answer, not a blank row: the
        // person chooses the framework at the board step anyway, so an absent one is fine here — and so is
        // a brief with no readings at all, because every point it did not read is a row the person can see
        // is empty rather than a count they cannot account for.
        let thin = r#"{ "summary": "something that reads a sensor", "requires": ["sensing.temperature"] }"#;
        let llm = FakeLlm::new(vec![Ok(thin.to_string())]);
        let brief = brief_with(&llm).expect("a framework is optional in a brief");
        assert_eq!(brief.framework, None);
        assert_eq!(brief.requires, vec!["sensing.temperature".to_string()]);
        assert!(brief.points.is_empty() && brief.forks.is_empty());
    }

    #[test]
    fn the_brief_phase_gives_up_naming_what_was_wrong() {
        let broken = PM25_BRIEF.replace("sensing.particulate", "sensing.particle");
        let llm = FakeLlm::new(vec![Ok(broken)]);
        let err = brief_with(&llm).expect_err("no valid brief, so a refusal");
        assert!(
            err.contains("no valid brief in 3 attempts"),
            "the attempts are bounded: {err}"
        );
        assert!(
            err.contains("sensing.particle"),
            "and the refusal names the bad path: {err}"
        );
        assert_eq!(llm.prompts().len(), MAX_DESIGN_ATTEMPTS);
    }

    #[test]
    fn an_unreachable_llm_is_reported_for_the_brief_too() {
        let llm = FakeLlm::new(vec![Err("no API key configured".to_string())]);
        let err = brief_with(&llm).expect_err("no answer, so a refusal");
        assert!(err.contains("was not answered"), "{err}");
        assert!(err.contains("no API key configured"), "{err}");
        assert_eq!(llm.prompts().len(), 1, "an unreachable LLM is not retried");
    }

    // --- the composition file: `composition.spire`, the source a person opens ---------------------

    /// The canonical **composition file** — the YAML a person opens. Read from disk rather than held as
    /// a const, because the point of the file is that it *is* a file: the test that opens it is the test
    /// that proves spire-code can.
    fn composition_file() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/example-composition.spire");
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} is not readable: {e}", path.display()))
    }

    #[test]
    fn the_composition_file_opens_into_the_spec() {
        // The project file a person edits is a complete composition: it parses, it validates, and its
        // units are the ones a reviewer reads.
        let spec = parse_composition(&composition_file())
            .unwrap_or_else(|e| panic!("the canonical composition should parse: {e}"));
        assert_eq!(spec.framework, ApplicationFramework::Actors);
        assert_eq!(spec.board.chip, "esp32s3");
        assert_eq!(spec.board.bsp, "m5stack_core_s3");
        validate(&spec).expect("the canonical composition validates");

        let by_id = |id: &str| spec.units.iter().find(|u| u.id == id).expect(id);
        assert_eq!(by_id("sps30").role, Some(ComponentRole::Driver));
        assert_eq!(by_id("air_quality").message.as_deref(), Some("Reading"));
        assert_eq!(
            by_id("air_quality").uses,
            vec!["moving_average".to_string()]
        );
        // And the **resources** layer is in the file a person opens, not only in the prompt: the example
        // is what teaches the format, so a layer missing from it is a layer nobody writes.
        let display = spec
            .resource("display")
            .expect("the board's own display is declared");
        assert_eq!(display.roles, vec!["media.display".to_string()]);
        assert_eq!(display.via, Some(ResourceVia::Board));
        let sps30 = spec
            .resource("sps30")
            .expect("the added sensor is declared");
        assert_eq!(sps30.via, Some(ResourceVia::Library));
        assert_eq!(sps30.address, "0x69", "a quoted address keeps its text");
        assert_eq!(spec.resources.len(), 5, "the example shows the layer whole");
        // The facet annotations converge into the units, not into a block of their own.
        assert!(by_id("sampler").sleeps);
        assert_eq!(by_id("sampler").wake.as_deref(), Some("timer@1s"));
        // And the product-wide facts sit in the facet blocks.
        assert_eq!(spec.power.as_ref().unwrap().target_days, Some(30));
        assert_eq!(
            spec.storage.as_ref().unwrap().medium.as_deref(),
            Some("flash")
        );
        assert_eq!(
            spec.network.as_ref().unwrap().transport.as_deref(),
            Some("wifi")
        );
        assert_eq!(
            spec.security.as_ref().unwrap().requires,
            vec!["tls".to_string()]
        );

        // The **English** rides in the file a person opens, at both levels: the whole application's prose
        // and each actor's own sentence. No rule read it — the `validate` call above passed — which is the
        // point: the words are the person's, and the structure is what is checked.
        assert!(
            spec.description.contains("air-quality monitor"),
            "the whole-application prose is read: {:?}",
            spec.description
        );
        assert_eq!(
            by_id("view").description.as_deref(),
            Some("paints the reading and pages between the three screens on a gesture.")
        );
        // A unit that states none is honestly absent, not an empty string.
        assert!(by_id("sps30").description.is_none());

        // And the **messages** layer is in the file for the same reason the resources layer is: the example
        // is what teaches the format, so a layer missing from it is a layer nobody writes. It holds both
        // kinds of declaration — a **type** with fields, and a **set** whose kinds include that type.
        let reading = spec
            .messages
            .iter()
            .find(|d| d.id == "Reading")
            .expect("the reading air_quality posts is declared as a type");
        assert_eq!(
            reading
                .fields
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["pm_2_5", "pm_10"],
            "the declared type carries the fields the design decided"
        );
        assert_eq!(reading.fields[0].r#type.as_deref(), Some("uint16"));
        assert_eq!(
            reading.fields[0].description.as_deref(),
            Some("PM2.5 as a raw count, µg/m³")
        );
        assert_eq!(
            reading.fields[1].description, None,
            "a field may omit its description"
        );
        let set = spec
            .messages
            .iter()
            .find(|d| d.id == "screen_update")
            .expect("the view's inbox is a declared set");
        assert_eq!(
            set.kinds,
            vec!["Reading".to_string(), "Gesture".to_string()],
            "the set's kinds are shared types, and a declared one is named by id"
        );
        assert_eq!(
            by_id("view").message.as_deref(),
            Some("screen_update"),
            "the view's inbox is the declared set, not a bare message"
        );
    }

    #[test]
    fn the_description_survives_a_render_and_reparse() {
        // The prose is part of the spec, so rendering the composition writes it and reading it back yields
        // it again — the same round trip the structural fields take. Without this, a person's words would
        // be silently dropped the moment a scaffold re-rendered the file from the parsed spec.
        use crate::build::idf_projects::render_composition;
        let spec = parse_composition(&composition_file()).expect("the composition parses");
        let rendered = render_composition(&spec).expect("the composition renders");
        let again = parse_composition(&rendered).expect("the rendered composition parses");
        assert_eq!(
            spec.description, again.description,
            "the whole-application prose survives the render"
        );
        assert_eq!(
            spec.units[0].description, again.units[0].description,
            "a unit's prose survives the render"
        );
        assert_eq!(spec, again, "a render and reparse is the identity");
    }

    #[test]
    fn the_description_is_not_read_by_validate() {
        // Prose is not a rule. A description that is nonsense — a bare colon, a URL, punctuation — is
        // accepted, because a rule over free text would be a rule over nothing. What is checked is the
        // structure; what the person *meant* is the person's to know.
        let mut spec = spec(PM25_METER);
        spec.description =
            "!!!: not: a: sentence, and not one this or any validator reads".to_string();
        spec.units[0].description = Some("...".to_string());
        validate(&spec).expect("prose is not what validate reads");
    }

    #[test]
    fn a_composition_without_a_description_still_parses() {
        // The field is additive and optional: the PM2.5 fixture predates it and must keep parsing, with
        // the absence read as an empty description rather than a failure.
        let spec = spec(PM25_METER);
        assert!(
            spec.description.is_empty(),
            "no description is an empty one"
        );
        assert!(
            spec.units.iter().all(|u| u.description.is_none()),
            "and no unit carries one either"
        );
    }

    #[test]
    fn the_composition_and_its_json_record_are_the_same_spec() {
        // The two forms are one composition: YAML is the source, JSON is the generated record the fill
        // reads back. This is the invariant that keeps them from drifting, not a coincidence.
        let from_text = parse_composition(&composition_file()).expect("the composition parses");
        let json = serde_json::to_string_pretty(&from_text).expect("the spec serializes");
        let from_json = parse_spec(&json).expect("the generated record parses");
        assert_eq!(from_text, from_json, "the two forms are one spec");
        // Serializing the record again changes nothing, which is what makes it *generated*.
        assert_eq!(json, serde_json::to_string_pretty(&from_json).unwrap());
    }

    #[test]
    fn a_spec_without_facets_serializes_exactly_as_it_did_before() {
        // The facet fields are additive: a composition that says nothing about them writes the same JSON
        // record it wrote before facets existed, so nothing downstream has to know they exist.
        let json = serde_json::to_string_pretty(&spec(PM25_METER)).unwrap();
        for absent in [
            "\"sleeps\"",
            "\"wake\"",
            "\"storage_role\"",
            "\"network_role\"",
            "\"power\": {",
            "\"storage\": {",
            "\"network\": {",
            "\"security\": {",
        ] {
            assert!(!json.contains(absent), "{absent} was written:\n{json}");
        }
    }

    #[test]
    fn a_json_answer_still_parses_as_a_composition() {
        // JSON is a subset of YAML, so the model's habit of answering in JSON keeps working — the fence
        // the JSON reader forgives is forgiven here too.
        let spec = parse_composition(&format!("```json\n{PM25_METER}\n```"))
            .expect("a fenced JSON answer is a composition");
        assert_eq!(spec.framework, ApplicationFramework::Actors);
        assert_eq!(spec.units.len(), 8);
    }

    #[test]
    fn a_scalar_that_looks_like_a_number_keeps_its_text_in_a_string_field() {
        // What YAML actually does here, pinned rather than assumed: a `String` field takes the scalar's
        // text, so `address: 0x69` and `address: "0x69"` are the same address. The canonical file quotes
        // it anyway — a quoted address means the same thing in every YAML parser, and it reads to a person
        // as text rather than as a number — but correctness does not depend on the quotes.
        for written in ["0x69", "\"0x69\""] {
            let text = format!(
                "framework: actors\nboard: {{chip: esp32s3}}\n\
                 resources:\n  - {{name: sps30, role: sensing.particulate, via: library, \
                 bus: i2c, address: {written}}}\nunits: []\nwiring: []\n"
            );
            let spec = parse_composition(&text)
                .unwrap_or_else(|e| panic!("`address: {written}` should parse: {e}"));
            assert_eq!(spec.resources[0].address, "0x69", "written as `{written}`");
        }
    }

    #[test]
    fn a_value_of_the_wrong_type_is_refused_with_a_location() {
        // The strictness that matters: every field is typed, so a value that is not that type is refused
        // *and names where* — rather than being coerced, or quietly dropped, in the record of what was
        // agreed.
        //
        // `on`/`off`/`yes`/`no` are the ones worth pinning: YAML 1.1 read them as booleans and a person
        // will write them meaning exactly that, but here they are the *strings* they look like — so
        // `sleeps: on` is an error rather than a silent `true`.
        let sleeping = |value: &str| {
            format!(
                "framework: actors\nboard: {{chip: esp32s3}}\n\
                 units:\n  - {{id: u, kind: actor, message: Tick, sleeps: {value}}}\nwiring: []\n"
            )
        };
        let budgeted = |value: &str| {
            format!(
                "framework: actors\nboard: {{chip: esp32s3}}\n\
                 units:\n  - {{id: u, kind: actor, message: Tick}}\npower: {{target_days: {value}}}\n\
                 wiring: []\n"
            )
        };
        for (text, field) in [
            (sleeping("on"), "sleeps"),
            (sleeping("yes"), "sleeps"),
            (sleeping("0x69"), "sleeps"),
            (budgeted("forever"), "target_days"),
            (budgeted("true"), "target_days"),
        ] {
            let err = parse_composition(&text)
                .expect_err("a value of the wrong type is refused rather than coerced");
            assert!(err.contains(field), "the refusal names the field: {err}");
            assert!(err.contains("line"), "and where it is: {err}");
        }
    }

    #[test]
    fn a_composition_that_is_not_syntactically_correct_is_refused_with_a_location() {
        // "Syntactically correct" is the requirement, so a file that does not parse is not a composition —
        // and the refusal names where, because that is what a person editing the file needs.
        let broken = "framework: actors\nboard: {chip: esp32s3\nunits: []\n";
        let err = parse_composition(broken).expect_err("a broken file is not a composition");
        assert!(
            err.contains("did not parse"),
            "the refusal names the parse: {err}"
        );
        assert!(err.contains("line"), "and where it is: {err}");
    }

    /// **The `resources` layer**: the devices an application declares, and the rule that a `uses`
    /// reaches one of them. The two halves of one idea — the set a person reviews is the set the
    /// application has — so every case here starts from the PM2.5 example with the board's own parts
    /// added to the block it already carries: the two drivers this application adds, then the screen,
    /// the panel and the gauge the board brings.
    mod resources {
        use super::*;

        /// The PM2.5 meter with the board's own parts added to its `resources` block, as a composition
        /// writes one. Both driver resources share their component's id, which is the rule: one device,
        /// one word. Each declared resource is then owned by the one actor that holds it — the board's
        /// parts by the actors that state them, the two drivers by `sampler` — because that is what a
        /// `uses` *is*.
        fn declared() -> String {
            let with_resources = PM25_METER.replace(
                r#""resources": ["#,
                r#""resources": [
                     { "name": "display", "role": "media.display", "via": "board" },
                     { "name": "touch_panel", "role": "media.touch", "via": "board",
                       "bus": "i2c_internal", "address": "0x38" },
                     { "name": "battery", "role": "power.battery", "via": "board" },"#,
            );
            assert_ne!(
                with_resources, PM25_METER,
                "the fixture has the block to add"
            );
            // Each declared resource has exactly one owner, so the actors that hold the board's parts
            // state it: the screen is the view's, the panel is touch's, the gauge is power's. (`sampler`
            // already owns `sps30` and `sht20`.) Ownership is what a `uses` is, not a separate field.
            let owned = with_resources
                .replace(
                    r#""state": "the LVGL screen""#,
                    r#""state": "the LVGL screen", "uses": ["display"]"#,
                )
                .replace(
                    r#""state": "menu and calibration""#,
                    r#""state": "menu and calibration", "uses": ["touch_panel"]"#,
                )
                .replace(
                    r#""state": "the battery gauge""#,
                    r#""state": "the battery gauge", "uses": ["battery"]"#,
                );
            assert_ne!(
                owned, with_resources,
                "the fixture has the actors to extend"
            );
            owned
        }

        /// The declared set with one fault written into it, at the point the fault belongs to — the same
        /// structure [`refusal`] uses, against the spec that has the block.
        fn rewritten(from: &str, to: &str) -> Vec<String> {
            refusal(&declared(), from, to)
        }

        #[test]
        fn the_declared_resources_are_the_devices_the_application_has() {
            let spec = spec(&declared());
            assert_eq!(spec.resources.len(), 5);
            validate(&spec).expect("a declared set validates");
            assert_eq!(
                spec.resource("sps30").expect("declared").roles,
                vec!["sensing.particulate".to_string()],
                "a driver's resource and its component carry one name, and the resource says what it is"
            );
        }

        /// A **multi-role** resource: one device (the SHT20), two capabilities. The spec carries both
        /// roles, the driver is one component found by name, and a `uses` of `sht20` reaches a device
        /// that answers two requirements at once — which is the whole of Phase 0.
        #[test]
        fn a_resource_may_name_several_roles() {
            let text = r#"
            {
              "framework": "actors",
              "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3", "hal": "m5unified" },
              "resources": [
                { "name": "sht20", "roles": ["sensing.temperature", "sensing.humidity"],
                  "via": "library", "bus": "grove.a", "address": "0x40" }
              ],
              "units": [
                { "id": "sht20", "kind": "component", "role": "driver", "source": "stub",
                  "provides": "temperature and humidity", "bus": "i2c" },
                { "id": "sampler", "kind": "actor", "message": "Tick", "uses": ["sht20"],
                  "sends_to": ["view"] },
                { "id": "view", "kind": "actor", "message": "Report" }
              ],
              "wiring": ["sampler -> view"]
            }"#;
            let spec = parse_spec(text).expect("a multi-role resource parses");
            assert_eq!(
                spec.resource("sht20").expect("declared").roles,
                vec![
                    "sensing.temperature".to_string(),
                    "sensing.humidity".to_string()
                ],
                "one device, both capabilities"
            );
            validate(&spec).expect("a part that is two capabilities validates");

            // The scalar form is the same field, read as a one-element list — the back-compat sugar.
            let sugared = parse_spec(&text.replace(
                r#""roles": ["sensing.temperature", "sensing.humidity"]"#,
                r#""role": "sensing.temperature""#,
            ))
            .expect("the scalar `role` still parses");
            assert_eq!(
                sugared.resource("sht20").expect("declared").roles,
                vec!["sensing.temperature".to_string()],
                "`role: a` is sugar for `roles: [a]`"
            );

            // One bad name in the list is refused — per role, naming which one.
            let broken = parse_spec(&text.replace(r#""sensing.humidity""#, r#""sensing.humidty""#))
                .expect("the spec still parses; the typo is caught by validate, not the reader");
            let problems = validate(&broken).expect_err("a bad role in the list is refused");
            assert!(
                problems.iter().any(|p| p.contains("sensing.humidty")),
                "the typo is named: {problems:?}"
            );
        }

        #[test]
        fn a_unit_may_use_a_part_of_the_board_that_has_no_component() {
            // The rule the layer exists for: `display`, `touch_panel` and `battery` are the *board's* —
            // reached through the BSP, with no component of this project in between — and a unit names
            // them out of `resources`, exactly as it names a component. The fixture owns each one, so
            // this is also where ownership shows: the board part is what the actor's `uses` names.
            let spec = spec(&declared());
            validate(&spec).expect("a board part is reachable by name");
            let by_id = |id: &str| spec.units.iter().find(|u| u.id == id).expect(id);
            assert_eq!(by_id("view").uses, vec!["display".to_string()]);
            assert_eq!(by_id("power").uses, vec!["battery".to_string()]);
        }

        #[test]
        fn a_device_nobody_declared_is_refused() {
            // The refusal that makes "nothing invented" checkable: a unit cannot reach hardware this
            // application does not have, however plausible the part.
            let problems = rewritten(
                r#""uses": ["sps30", "sht20"]"#,
                r#""uses": ["sps30", "sht20", "bme680"]"#,
            );
            refused(&problems, "nor a resource it declares");
        }

        #[test]
        fn a_resource_role_the_vocabulary_does_not_know_is_refused() {
            // A capability path is the vocabulary's, so a name nobody named is a *misspelling* — the
            // same refusal a board gets, because the alternative is reading a typo as "no such device".
            let problems = rewritten(
                r#""role": "sensing.particulate", "via": "library""#,
                r#""role": "sensing.particles", "via": "library""#,
            );
            refused(&problems, "not one the vocabulary knows");
        }

        #[test]
        fn a_resource_that_does_not_say_how_it_is_reached_is_refused() {
            let problems = rewritten(
                r#"{ "name": "battery", "role": "power.battery", "via": "board" }"#,
                r#"{ "name": "battery", "role": "power.battery" }"#,
            );
            refused(&problems, "does not say how it is reached");
        }

        #[test]
        fn a_resource_declared_twice_is_refused() {
            // A name is what a `uses` resolves *by*, so two resources sharing one would make every
            // `uses` of it ambiguous.
            let problems = rewritten(
                r#"{ "name": "battery", "role": "power.battery", "via": "board" }"#,
                r#"{ "name": "display", "role": "power.battery", "via": "board" }"#,
            );
            refused(&problems, "is declared twice");
        }

        #[test]
        fn a_driver_resource_without_its_driver_component_is_refused() {
            // A part the application drives needs the component that drives it: the resource *is* its
            // driver's id, so a design that declares the device and forgets the driver has a hole in it.
            let problems = rewritten(
                r#""name": "sps30", "role": "sensing.particulate", "via": "library""#,
                r#""name": "sps30x", "role": "sensing.particulate", "via": "library""#,
            );
            refused(&problems, "no driver component of that name");
        }

        #[test]
        fn a_board_resource_shadowing_a_unit_is_refused() {
            // The word belongs to the board's part, and a `uses` resolves a unit *before* a resource — so
            // a unit of the same name would be reached instead of the part, silently.
            let problems = rewritten(
                r#"{ "name": "battery", "role": "power.battery", "via": "board" }"#,
                r#"{ "name": "moving_average", "role": "power.battery", "via": "board" }"#,
            );
            refused(&problems, "also has a unit of that name");
        }

        #[test]
        fn a_driver_with_no_declared_resource_is_refused() {
            // A driver's bus and address live in a resource of its own name. Dropping that resource
            // leaves the driver reached by a `uses` but with nowhere its address is stated.
            let problems = rewritten(
                r#"        { "name": "sps30", "role": "sensing.particulate", "via": "library",
          "bus": "i2c", "address": "0x69" },
"#,
                "",
            );
            refused(&problems, "is not declared as a resource");
        }

        #[test]
        fn a_resource_used_by_two_units_is_refused() {
            // Exclusivity, the rule that makes ownership checkable: a device is held in one actor's
            // state, so a second `uses` of it is *sharing* — and the model's answer is that the second
            // actor messages the owner instead.
            let problems = rewritten(
                r#""uses": ["moving_average"], "sends_to": ["view"]"#,
                r#""uses": ["moving_average", "sht20"], "sends_to": ["view"]"#,
            );
            refused(&problems, "is used by");
        }

        #[test]
        fn a_declared_resource_nobody_uses_is_refused() {
            // The other half: a device was selected to be driven, so *some* unit has to own it. Dropping
            // it from the only actor that used it leaves it declared for nothing.
            let problems = rewritten(
                r#""uses": ["sps30", "sht20"], "sends_to": ["air_quality"]"#,
                r#""uses": ["sps30"], "sends_to": ["air_quality"]"#,
            );
            refused(&problems, "is declared but no unit uses it");
        }

        #[test]
        fn a_shared_pure_library_component_is_still_allowed() {
            // The distinction the rule turns on: a *device* is owned, an *algorithm* is used. Two actors
            // that both reach the same `library` component share code, not hardware, so this stays legal
            // — `moving_average` is not a resource, only a component.
            let shared = declared().replace(
                r#""uses": ["sps30", "sht20"], "sends_to": ["air_quality"]"#,
                r#""uses": ["sps30", "sht20", "moving_average"], "sends_to": ["air_quality"]"#,
            );
            assert_ne!(shared, declared(), "the fixture has the actor to extend");
            validate(&spec(&shared)).expect("a library component is an algorithm, not a device");
        }
    }

    /// The **assigned composition** the Swift actor-assignment step writes — an `actors` spec with the
    /// driver components the declared resources imply. It is a fixture because it is the *contract*:
    /// the step is only allowed to emit this structure, so a spec it would produce has to validate here.
    fn assigned_composition() -> &'static str {
        r#"
        {
          "framework": "actors",
          "board": { "chip": "esp32s3", "bsp": "m5stack_core_s3", "hal": "m5unified" },
          "resources": [
            { "name": "display", "role": "media.display", "via": "board", "bus": "display" },
            { "name": "sps30", "role": "sensing.particulate", "via": "library", "bus": "i2c", "address": "0x69" }
          ],
          "units": [
            { "id": "sps30", "kind": "component", "role": "driver", "source": "stub", "provides": "sensing.particulate", "bus": "i2c" },
            { "id": "sampler", "kind": "actor", "message": "Tick", "state": "reads the sensor", "uses": ["sps30"], "sends_to": ["view"] },
            { "id": "view", "kind": "actor", "message": "Report", "uses": ["display"] }
          ],
          "wiring": ["sampler -> view"]
        }
        "#
    }

    /// The structure the Swift actor step writes — board, the resources and the drivers they imply, the
    /// actors that own them, and the edges "sends to" states — validates with no complaints. This is
    /// the seam the UI's live rules mirror: if the two ever disagree, this fixture is the one the core
    /// actually reads.
    #[test]
    fn the_actor_assignment_step_produces_a_valid_spec() {
        let spec = spec(assigned_composition());
        assert_eq!(spec.framework, ApplicationFramework::Actors);
        validate(&spec).expect("the assigned composition validates");

        let by_id = |id: &str| spec.units.iter().find(|u| u.id == id).expect(id);
        // The `library` resource *is* its driver's id — the rule the step builds the driver around.
        assert_eq!(by_id("sps30").kind, UnitKind::Component);
        assert_eq!(by_id("sps30").role, Some(ComponentRole::Driver));
        assert_eq!(by_id("sps30").source, Some(UnitSource::Stub));
        assert_eq!(by_id("sps30").bus.as_deref(), Some("i2c"));
        // The board's own part has no component of this project: the BSP reaches it.
        assert!(spec.units.iter().all(|u| u.id != "display"));
        // Ownership: each resource is `uses`-ed by exactly the one actor the step assigned it to.
        assert_eq!(by_id("sampler").uses, vec!["sps30".to_string()]);
        assert_eq!(by_id("view").uses, vec!["display".to_string()]);
        // "sends to" is the source of truth, and the wiring is its rendering.
        assert_eq!(spec.wiring, vec!["sampler -> view".to_string()]);
        // The address lives in the resource the driver is declared by, not in a block of its own.
        assert_eq!(spec.resource("sps30").expect("declared").address, "0x69");
    }
}
