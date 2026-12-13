//! Opening a file migrates it once to the current format (`migrate::migrate_file`).

use heda_core::defaults::PEC_2017_REVISION;
use heda_core::dispatch::dispatch;
use heda_core::migrate::migrate_file;
use heda_core::session::Session;
use serde_json::{json, Value};

fn project() -> Value {
    json!({ "id": "project", "project_name": "Legacy", "settings": {}, "root_node_id": "root" })
}

/// A file from before canonical values: labels everywhere, no PEC 2017 revision.
fn legacy_nodes() -> Vec<Value> {
    vec![
        json!({
            "id": "root", "node_type": "root", "child_ids": ["panel", "load"],
            "highest_unit_form": { "distribution_unit": "Transformer", "phase": "1P" }
        }),
        json!({
            "id": "panel", "node_type": "panel", "parent_id": "root", "child_ids": [],
            "panel_data": {
                "name": "LP-1", "ambient_temperature": 30,
                "terminal_temperature": "Standard Temperature", "phase": "3P-Y"
            }
        }),
        json!({
            "id": "load", "node_type": "load", "parent_id": "root", "child_ids": [],
            "load_data": {
                "load_description": "10 - Lighting", "ambient_temperature": 30,
                "terminal_temperature": "Standard Temperature", "quantity": 10, "varies": "0",
                "continuous": false, "load_type": "General Lighting", "config_preference": "CUSTOM"
            }
        }),
    ]
}

fn migrate(nodes: Vec<Value>) -> Vec<Value> {
    migrate_file(project(), nodes).unwrap().nodes
}

fn by_id<'a>(nodes: &'a [Value], id: &str) -> &'a Value {
    nodes.iter().find(|node| node["id"] == id).unwrap()
}

#[test]
fn replaces_legacy_labels_with_canonical_values() {
    let nodes = migrate(legacy_nodes());
    assert_eq!(nodes[0]["highest_unit_form"]["phase"], "one_phase");
    assert_eq!(nodes[1]["panel_data"]["phase"], "three_phase_wye");
    // Revision 7: the stored terminal temperature is dropped (every termination sizes
    // by PEC 2017 1.10.1.15(C)(1)'s standard rule), whatever it held.
    assert_eq!(nodes[1]["panel_data"].get("terminal_temperature"), None);
    assert_eq!(nodes[2]["load_data"].get("terminal_temperature"), None);
    assert_eq!(nodes[2]["load_data"]["load_type"], "general_lighting");
}

#[test]
fn a_current_file_only_gains_missing_defaults() {
    let mut nodes = migrate(legacy_nodes());
    let again = migrate(nodes.clone());
    assert_eq!(again, nodes);
    // Fields the engine does not model are kept as they were.
    nodes[2]["load_data"]["future_field"] = json!("kept");
    assert_eq!(migrate(nodes)[2]["load_data"]["future_field"], "kept");
}

#[test]
fn leaves_unknown_values_for_newer_formats_alone() {
    let mut nodes = legacy_nodes();
    nodes[1]["panel_data"]["phase"] = json!("future_phase");
    nodes[2]["load_data"]["load_type"] = json!("future_load");
    let nodes = migrate(nodes);
    assert_eq!(nodes[1]["panel_data"]["phase"], "future_phase");
    assert_eq!(nodes[2]["load_data"]["load_type"], "future_load");
}

#[test]
fn completes_every_node_with_its_defaults_and_the_project_with_settings() {
    let mut nodes = legacy_nodes();
    nodes[1]["pole"] = json!("3");
    let migrated = migrate_file(json!({ "id": "project" }), nodes).unwrap();
    assert_eq!(migrated.project["settings"], json!({}));
    assert_eq!(migrated.nodes[1]["pole"], "3");
    for node in &migrated.nodes {
        assert_eq!(node["conductor_sets"], 1);
        assert_eq!(node["conductor_insulation"], "THHN-Cu");
        assert_eq!(node["egc_insulation"], "TW-Cu");
        assert_eq!(node["conduit_type"], "PVC");
        assert_eq!(node["kaic"], "5");
        assert_eq!(node["is_at_used_as_currents_value"], false);
    }
}

#[test]
fn rewrites_untouched_single_phase_defaults_in_a_3p_y_file() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["phase"] = json!("3P-Y");
    for node in &mut nodes[1..] {
        node["pole"] = json!("2");
        node["conductor_qty"] = json!(2);
    }
    let nodes = migrate(nodes);
    // LP-1 is a 3P-Y panel: 3-pole, 3 phase + neutral (PEC 2017 App. D Ex. D6 6.3–6.4);
    // the lighting load is 1P line-to-neutral (D6 6.2).
    assert_eq!(
        (&nodes[1]["pole"], &nodes[1]["conductor_qty"]),
        (&json!("3"), &json!(4))
    );
    assert_eq!(
        (&nodes[2]["pole"], &nodes[2]["conductor_qty"]),
        (&json!("1"), &json!(2))
    );
    assert_eq!(nodes[0]["highest_unit_form"]["wye_circuit_defaults"], true);
}

#[test]
fn rewrites_3p_y_defaults_only_once() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["phase"] = json!("three_phase_wye");
    let mut nodes = migrate(nodes);
    // The user then picks 2-pole on two wires, saves and reopens.
    nodes[2]["pole"] = json!("2");
    nodes[2]["conductor_qty"] = json!(2);
    let reopened = migrate(nodes);
    assert_eq!(reopened[2]["pole"], "2");
    assert_eq!(reopened[2]["conductor_qty"], 2);
}

#[test]
fn keeps_poles_a_user_changed_and_single_phase_files_as_they_are() {
    let mut wye = legacy_nodes();
    wye[0]["highest_unit_form"]["phase"] = json!("three_phase_wye");
    wye[2]["pole"] = json!("2");
    wye[2]["conductor_qty"] = json!(3);
    assert_eq!(migrate(wye)[2]["pole"], "2");

    let mut single = legacy_nodes();
    single[2]["pole"] = json!("2");
    single[2]["conductor_qty"] = json!(2);
    assert_eq!(migrate(single)[2]["pole"], "2");
}

/// PEC 2017 2.40.1.15(A), (B) (PDF p.109): a pole on each ungrounded conductor. Revision 3
/// gives a breaker saved with fewer the circuit's count, once; enough poles stay as they are.
#[test]
fn gives_too_few_poles_one_on_each_ungrounded_conductor() {
    let mut delta = legacy_nodes();
    delta[0]["highest_unit_form"]["phase"] = json!("three_phase_delta");
    delta[1]["panel_data"]["phase"] = json!("three_phase_delta");
    delta[1]["pole"] = json!("2");
    delta[1]["conductor_qty"] = json!(3);
    delta[2]["pole"] = json!("1");
    let migrated = migrate(delta);
    // The delta panel is three-phase: 3; the lighting load is line to line: 2.
    assert_eq!(migrated[1]["pole"], "3");
    assert_eq!(migrated[1]["conductor_qty"], 3);
    assert_eq!(migrated[2]["pole"], "2");

    // A single-phase 230 V circuit has two ungrounded wires: a 1-pole breaker gets 2.
    let mut single = legacy_nodes();
    single[2]["pole"] = json!("1");
    assert_eq!(migrate(single)[2]["pole"], "2");
}

#[test]
fn flags_a_pre_pec_file_for_the_notice_then_marks_it_once() {
    let migrated = migrate_file(project(), legacy_nodes()).unwrap();
    assert!(migrated.pec_2017_migrated);
    let form = &migrated.nodes[0]["highest_unit_form"];
    assert_eq!(form["pec_2017_sizing"], true);
    assert_eq!(form["pec_2017_revision"], PEC_2017_REVISION);
    assert!(
        !migrate_file(project(), migrated.nodes)
            .unwrap()
            .pec_2017_migrated
    );
}

#[test]
fn flags_a_file_at_the_first_revision() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["pec_2017_sizing"] = json!(true);
    let migrated = migrate_file(project(), nodes).unwrap();
    assert!(migrated.pec_2017_migrated);
    assert_eq!(
        migrated.nodes[0]["highest_unit_form"]["pec_2017_revision"],
        PEC_2017_REVISION
    );
}

#[test]
fn skips_the_notice_for_a_file_with_only_its_root() {
    let mut nodes = legacy_nodes();
    nodes.truncate(1);
    nodes[0]["child_ids"] = json!([]);
    assert!(!migrate_file(project(), nodes).unwrap().pec_2017_migrated);
}

/// PEC 2017 2.10.1.11(C): small-appliance, laundry, bathroom and garage receptacle
/// circuits are 20 A; bathroom receptacles add no load by 2.20.2.5(J)(1).
#[test]
fn marks_dwelling_circuit_presets() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["pec_2017_sizing"] = json!(true);
    let preset = |id: &str, description: &str, preference: &str| {
        let mut node = nodes[2].clone();
        node["id"] = json!(id);
        node["load_data"]["load_description"] = json!(format!("1 - {description}"));
        node["load_data"]["varies"] = json!("1500");
        node["load_data"]["load_type"] = json!("convenience_outlet");
        node["load_data"]["config_preference"] = json!(preference);
        node
    };
    let added = [
        preset("bath", "Bathroom Branch Circuit", "DEFAULT"),
        preset("kitchen", "Small Appliance Load", "DEFAULT"),
        // A custom load keeps the VA the user typed, but is still the 20 A garage circuit.
        preset("custom", "Garage Branch Circuit", "CUSTOM"),
        preset("other", "Kitchen Outlets", "CUSTOM"),
    ];
    nodes.extend(added);
    let nodes = migrate(nodes);
    let load = |id| &by_id(&nodes, id)["load_data"];
    assert_eq!(
        (&load("bath")["dwelling_circuit"], &load("bath")["varies"]),
        (&json!("bathroom"), &json!("0"))
    );
    assert_eq!(load("kitchen")["dwelling_circuit"], "small_appliance");
    assert_eq!(load("kitchen")["varies"], "1500");
    assert_eq!(load("custom")["dwelling_circuit"], "garage");
    assert_eq!(load("custom")["varies"], "1500");
    assert!(load("other").get("dwelling_circuit").is_none());
}

#[test]
fn marks_dwelling_circuits_only_once() {
    let mut nodes = legacy_nodes();
    nodes[2]["load_data"]["load_description"] = json!("1 - Laundry Circuit Load");
    nodes[2]["load_data"]["config_preference"] = json!("DEFAULT");
    let mut nodes = migrate(nodes);
    assert_eq!(nodes[2]["load_data"]["dwelling_circuit"], "laundry");
    // The user then sets it to none.
    nodes[2]["load_data"]
        .as_object_mut()
        .unwrap()
        .remove("dwelling_circuit");
    assert!(migrate(nodes)[2]["load_data"]
        .get("dwelling_circuit")
        .is_none());
}

/// The revision-2 dwelling-circuit step runs on files below revision 2 only: a file
/// already at revision 3 whose user cleared a preset's marker keeps it cleared, and its VA.
#[test]
fn a_revision_3_file_keeps_its_dwelling_circuits_as_saved() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["pec_2017_revision"] = json!(3);
    nodes[2]["load_data"]["load_description"] = json!("1 - Laundry Circuit Load");
    nodes[2]["load_data"]["config_preference"] = json!("DEFAULT");
    nodes[2]["load_data"]["varies"] = json!("2000");
    let nodes = migrate(nodes);
    assert!(nodes[2]["load_data"].get("dwelling_circuit").is_none());
    assert_eq!(nodes[2]["load_data"]["varies"], "2000");
}

/// Old Appendix C metric designators become the PEC 2017 Table 10.1.1.4 trade sizes.
#[test]
fn maps_old_conduit_overrides_to_trade_sizes() {
    let mut nodes = legacy_nodes();
    nodes[1]["overrided_conduit_size"] = json!(21);
    nodes[2]["overrided_conduit_size"] = json!(155);
    let nodes = migrate(nodes);
    assert_eq!(nodes[1]["overrided_conduit_size"], 20);
    assert_eq!(nodes[2]["overrided_conduit_size"], 150);
}

#[test]
fn maps_conduit_overrides_only_once() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["pec_2017_sizing"] = json!(true);
    nodes[1]["overrided_conduit_size"] = json!(16);
    assert_eq!(migrate(nodes)[1]["overrided_conduit_size"], 16);
}

#[test]
fn rejects_two_nodes_with_one_id() {
    let mut nodes = legacy_nodes();
    nodes.push(nodes[1].clone());
    assert_eq!(
        migrate_file(project(), nodes).err().as_deref(),
        Some("Item with same id already exists")
    );
}

#[test]
fn open_file_answers_the_migrated_session_and_a_rejected_file_empties_it() {
    let mut session = Session::default();
    let opened = dispatch(
        &mut session,
        "open_file",
        json!({ "project": project(), "nodes": legacy_nodes() }),
    )
    .unwrap();
    assert_eq!(opened["pec_2017_migrated"], true);
    assert_eq!(opened["project"]["id"], "project");
    let ids: Vec<&str> = opened["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["root", "panel", "load"]);
    assert_eq!(opened["nodes"][1]["panel_data"]["phase"], "three_phase_wye");
    assert!(opened["rows"]["load"].is_object());

    let mut nodes = legacy_nodes();
    nodes.push(nodes[2].clone());
    let rejected = dispatch(
        &mut session,
        "open_file",
        json!({ "project": project(), "nodes": nodes }),
    );
    assert!(rejected.is_err());
    let snapshot = dispatch(&mut session, "snapshot", json!({})).unwrap();
    assert_eq!(snapshot["nodes"], json!([]));
    assert_eq!(snapshot["project"], Value::Null);
}

#[test]
fn revision_4_gives_general_lighting_presets_their_table_2_20_2_3_occupancy() {
    let lighting = |id: &str, description: &str| {
        json!({
            "id": id, "node_type": "load", "parent_id": "root",
            "load_data": { "load_description": description, "load_type": "general_lighting",
                "quantity": 100, "varies": "24", "config_preference": "DEFAULT" }
        })
    };
    let nodes = migrate(vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "one_phase", "pec_2017_revision": 3 } }),
        lighting("dwelling", "100 - Dwelling Unit"),
        lighting("office", "100 - Office Buildings"),
        lighting("other", "100 - Lobby"),
    ]);
    assert_eq!(
        by_id(&nodes, "dwelling")["load_data"]["occupancy"],
        "dwelling"
    );
    assert_eq!(by_id(&nodes, "office")["load_data"]["occupancy"], "offices");
    assert_eq!(by_id(&nodes, "other")["load_data"].get("occupancy"), None);
}

#[test]
fn revision_4_names_default_lighting_presets_in_va() {
    // PEC 2017 2.20.2.5(D): a luminaire is calculated at its maximum VA rating.
    let outlet = |id: &str, preference: &str| {
        json!({
            "id": id, "node_type": "load", "parent_id": "root",
            "load_data": { "load_description": "4 - Lighting Outlet (100W)",
                "load_type": "lighting_load", "quantity": 4, "varies": "100",
                "config_preference": preference }
        })
    };
    let nodes = migrate(vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "one_phase", "pec_2017_revision": 3 } }),
        outlet("default", "DEFAULT"),
        outlet("custom", "CUSTOM"),
    ]);
    let description = |id| by_id(&nodes, id)["load_data"]["load_description"].clone();
    assert_eq!(description("default"), "4 - Lighting Outlet (100 VA)");
    assert_eq!(description("custom"), "4 - Lighting Outlet (100W)");
}

/// Revision 5: the clothes dryer preset is marked a household dryer (PEC 2017 2.20.3.15),
/// once; a file already at revision 5 keeps what its user saved.
#[test]
fn marks_the_dryer_preset_once() {
    let mut nodes = legacy_nodes();
    nodes[0]["highest_unit_form"]["pec_2017_revision"] = json!(4);
    nodes[2]["load_data"]["load_description"] = json!("1 - Clothes Dryer (5000 VA)");
    nodes[2]["load_data"]["load_type"] = json!("convenience_outlet");
    let mut other = nodes[2].clone();
    other["id"] = json!("other");
    other["load_data"]["load_description"] = json!("1 - Dryer outlet");
    nodes.push(other);
    let mut nodes = migrate(nodes);
    assert_eq!(nodes[2]["load_data"]["appliance"], "dryer");
    assert!(by_id(&nodes, "other")["load_data"]
        .get("appliance")
        .is_none());
    nodes[2]["load_data"]
        .as_object_mut()
        .unwrap()
        .remove("appliance");
    assert!(migrate(nodes)[2]["load_data"].get("appliance").is_none());
}

/// `equipment` is optional: a file from before it opens without one, and a stored one is kept.
#[test]
fn equipment_is_kept_and_never_added() {
    let nodes = migrate(legacy_nodes());
    assert!(nodes
        .iter()
        .all(|node| node["load_data"].get("equipment").is_none()));
    let mut with = nodes.clone();
    with[2]["load_data"]["equipment"] = json!("welder");
    assert_eq!(migrate(with)[2]["load_data"]["equipment"], "welder");
}

/// Revision 6: a low-speed synchronous motor picked by horsepower, sized at the unity power
/// factor column of PEC 2017 Table 4.30.14.4 before, records 80 % (footnote 1, × 1.25), once;
/// a power factor its user chose, and any other motor, are left as they are.
#[test]
fn gives_low_speed_synchronous_motors_80_percent_power_factor_once() {
    let motor = |id: &str, motor_type: &str, pf: Option<f64>| {
        let mut data = json!({ "load_type": "three_phase_motor_horse_power", "quantity": 1,
            "varies": "68", "horsepower": "25", "motor_type": motor_type });
        if let Some(pf) = pf {
            data["synchronous_power_factor"] = json!(pf);
        }
        json!({ "id": id, "node_type": "load", "parent_id": "root", "load_data": data })
    };
    let root = |revision: u32| {
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_delta", "pec_2017_revision": revision } })
    };
    let nodes = migrate(vec![
        root(5),
        motor("old", "low_speed_synchronous", None),
        motor("chosen", "low_speed_synchronous", Some(1.0)),
        motor("cage", "squirrel_cage", None),
    ]);
    let pf = |id: &str| {
        by_id(&nodes, id)["load_data"]
            .get("synchronous_power_factor")
            .cloned()
    };
    assert_eq!(pf("old"), Some(json!(0.8)));
    assert_eq!(pf("chosen"), Some(json!(1.0)));
    assert_eq!(pf("cage"), None);
    let current = migrate(vec![root(6), motor("new", "low_speed_synchronous", None)]);
    assert!(by_id(&current, "new")["load_data"]
        .get("synchronous_power_factor")
        .is_none());
}
