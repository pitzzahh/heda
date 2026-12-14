//! Brings an opened file up to the current format before it becomes the session:
//! labels older versions stored become canonical values, 3P-Y files from before
//! three-phase support get their circuit defaults, the PEC 2017 sizing revision is
//! applied once, and every document is completed with its defaults.
//!
//! Each step runs once: a file records that it ran (`wye_circuit_defaults`,
//! `pec_2017_revision`), so what the user changes afterwards survives reopening.

use crate::defaults::{self, PEC_2017_REVISION};
use crate::model::{appliances, load_types, motor_types, occupancies, phases, Node};
use crate::num;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

/// An opened file, migrated: the project and nodes to open, and whether the file
/// predates the current PEC 2017 revision with circuits whose sizes may change.
pub struct Migrated {
    pub project: Value,
    pub nodes: Vec<Value>,
    pub pec_2017_migrated: bool,
}

/// Migrates a file's project and nodes. Fails, changing nothing, on two nodes with
/// one id: a tampered file must not replace one node with another.
pub fn migrate_file(mut project: Value, mut nodes: Vec<Value>) -> Result<Migrated, String> {
    let mut ids = HashSet::new();
    if !nodes.iter().all(|node| ids.insert(node["id"].as_str())) {
        return Err("Item with same id already exists".into());
    }
    let root = nodes.iter().position(|node| node["node_type"] == "root");
    let pec_2017_migrated =
        root.is_some_and(|root| revision_of(&nodes[root]) < PEC_2017_REVISION) && nodes.len() > 1;

    nodes.iter_mut().for_each(canonical_values);
    if let Some(root) = root {
        wye_defaults(&mut nodes, root);
        pec_2017_sizing(&mut nodes, root);
    }
    nodes.iter_mut().for_each(defaults::with_node_defaults);
    defaults::with_project_defaults(&mut project);
    Ok(Migrated {
        project,
        nodes,
        pec_2017_migrated,
    })
}

// Old files stored labels; each maps to its canonical value.
const LEGACY_PHASES: [(&str, &str); 3] = [
    ("1P", phases::ONE_PHASE),
    ("3P-Y", phases::THREE_PHASE_WYE),
    ("3P-Δ", phases::THREE_PHASE_DELTA),
];

const LEGACY_LOAD_TYPES: [(&str, &str); 6] = [
    ("Lighting Load", load_types::LIGHTING_LOAD),
    ("Convenience Outlet", load_types::CONVENIENCE_OUTLET),
    ("General Lighting", load_types::GENERAL_LIGHTING),
    (
        "1P Motor - Rated Horse Power",
        load_types::ONE_P_MOTOR_HORSE_POWER,
    ),
    (
        "1P Motor - Rated Current",
        load_types::ONE_P_MOTOR_RATED_CURRENT,
    ),
    ("Heating Equipment", load_types::HEATING_EQUIPMENT),
];

/// Replaces a legacy label at `node[group][field]`; any other value, including one
/// from a newer version, stays as it is.
fn canonical(node: &mut Value, group: &str, field: &str, legacy: &[(&str, &str)]) {
    let Some(value) = node.get_mut(group).and_then(|group| group.get_mut(field)) else {
        return;
    };
    if let Some((_, canonical)) = legacy.iter().find(|(label, _)| value == label) {
        *value = json!(canonical);
    }
}

fn canonical_values(node: &mut Value) {
    canonical(node, "panel_data", "phase", &LEGACY_PHASES);
    canonical(node, "load_data", "load_type", &LEGACY_LOAD_TYPES);
    canonical(node, "highest_unit_form", "phase", &LEGACY_PHASES);
}

/// heda sizes every termination by PEC 2017 1.10.1.15(C)(1)'s standard rule (60 °C to
/// 100 A, 75 °C above), so the stored terminal temperature never changed a size:
/// revision 7 drops the field rather than keep offering 60/75/90 choices that do
/// nothing (and (C)(1)(a)(3)'s listed-75 °C equipment is not modeled).
fn drop_terminal_temperature(node: &mut Value) {
    for group in ["panel_data", "load_data"] {
        if let Some(obj) = node.get_mut(group).and_then(Value::as_object_mut) {
            obj.remove("terminal_temperature");
        }
    }
}

/// Sets `node[group][field]`, creating `group` when the node has none.
fn set(node: &mut Value, group: &str, field: &str, value: Value) {
    if !node[group].is_object() {
        node[group] = json!({});
    }
    node[group][field] = value;
}

/// 3P-Y roots could be created in late 2024, before three-phase support; their
/// circuits kept the single-phase defaults (2-pole, 2 conductors). Once per file,
/// those untouched defaults become the 400Y/230 V ones (`defaults::circuit_defaults`);
/// after it, 2-pole on two wires in a 3P-Y file is the user's own choice.
fn wye_defaults(nodes: &mut [Value], root: usize) {
    let form = &nodes[root]["highest_unit_form"];
    if form["phase"] != phases::THREE_PHASE_WYE || num::is_set(&form["wye_circuit_defaults"]) {
        return;
    }
    set(
        &mut nodes[root],
        "highest_unit_form",
        "wye_circuit_defaults",
        json!(true),
    );
    for (index, node) in nodes.iter_mut().enumerate() {
        if index == root || node["pole"] != "2" || node["conductor_qty"] != 2 {
            continue;
        }
        if let Some((pole, qty)) = defaults::circuit_defaults(node, Some(phases::THREE_PHASE_WYE)) {
            node["pole"] = json!(pole);
            node["conductor_qty"] = json!(qty);
        }
    }
}

/// The PEC 2017 sizing revision a file was migrated to. 1: the sizing tables (breaker
/// ratings, Ch. 10 conduit fill, heating at 125 %), once marked only by `pec_2017_sizing`.
/// 2: conductors by 3.10.2.6(B) and 1.10.1.15(C), continuous loads, dwelling circuits
/// and motor feeders. 3: a pole on each ungrounded conductor (2.40.1.15). 4: general
/// lighting occupancies (Table 2.20.2.3), lighting presets in VA (2.20.2.5(D)).
/// 5: household dryers (Table 2.20.3.15). 6: low-speed synchronous motor power factor (Table
/// 4.30.14.4 footnote 1).
fn revision_of(root: &Value) -> u32 {
    let form = &root["highest_unit_form"];
    match form["pec_2017_revision"].as_f64() {
        // A hand-edited fraction or negative reads as the revision below it.
        Some(revision) => revision.max(0.0) as u32,
        None => u32::from(num::is_set(&form["pec_2017_sizing"])),
    }
}

// Conduit overrides saved before the PEC 2017 audit used the Appendix C metric
// designators; each maps to the same trade size under its PEC 2017 Table 10.1.1.4
// raceway size.
const LEGACY_CONDUIT_SIZES: [(f64, u32); 13] = [
    (16.0, 15),
    (21.0, 20),
    (27.0, 25),
    (35.0, 32),
    (41.0, 40),
    (53.0, 50),
    (63.0, 65),
    (78.0, 80),
    (91.0, 90),
    (103.0, 100),
    (128.0, 130),
    (129.0, 130),
    (155.0, 150),
];

/// The dwelling-unit receptacle presets of PEC 2017 2.10.1.11(C), each a 20 A circuit,
/// with the VA the app gives them: 1500 VA for small-appliance and laundry circuits
/// (2.20.3.13(A), (B)); bathroom and garage receptacles are already in the 24 VA/m²
/// general lighting load (2.20.2.5(J)(1)). Same as the presets in `DEFAULT_LOADS`.
const DWELLING_PRESETS: [(&str, &str, &str); 4] = [
    ("Small Appliance Load", "small_appliance", "1500"),
    ("Laundry Circuit Load", "laundry", "1500"),
    ("Bathroom Branch Circuit", "bathroom", "0"),
    ("Garage Branch Circuit", "garage", "0"),
];

/// Revision 2: a load named after a dwelling-circuit preset gets its 2.10.1.11(C)
/// marker, which keeps it at 20 A. A default load also takes the preset's VA, since
/// default loads cannot edit theirs; a custom load keeps the VA the user typed.
fn dwelling_circuit(node: &mut Value) {
    let load = &node["load_data"];
    if !load.is_object() || num::is_set(&load["dwelling_circuit"]) {
        return;
    }
    let description = preset_name(load);
    let Some((_, circuit, varies)) = DWELLING_PRESETS
        .iter()
        .find(|(preset, _, _)| Some(*preset) == description)
    else {
        return;
    };
    let is_default = load["config_preference"] == "DEFAULT";
    node["load_data"]["dwelling_circuit"] = json!(circuit);
    if is_default {
        node["load_data"]["varies"] = json!(varies);
    }
}

/// The clothes dryer preset in `DEFAULT_LOADS`.
const DRYER_PRESET: &str = "Clothes Dryer (5000 VA)";

/// Revision 5: a load named after the dryer preset is marked a household dryer, which
/// takes the demand factors of Table 2.20.3.15 (and at least 5000 VA, 2.20.3.15).
fn dryer(node: &mut Value) {
    let load = &node["load_data"];
    if load.is_object()
        && !num::is_set(&load["appliance"])
        && preset_name(load) == Some(DRYER_PRESET)
    {
        node["load_data"]["appliance"] = json!(appliances::DRYER);
    }
}

/// Revision 6: a low-speed synchronous motor picked by horsepower, sized until now at the
/// unity power factor column of Table 4.30.14.4, records 80 %, footnote 1's most current
/// (× 1.25), which heda now takes when none is given.
fn synchronous_power_factor(node: &mut Value) {
    let load = &node["load_data"];
    if load["load_type"] == load_types::THREE_P_MOTOR_HORSE_POWER
        && load["motor_type"] == motor_types::LOW_SPEED_SYNCHRONOUS
        && !num::is_set(&load["synchronous_power_factor"])
    {
        node["load_data"]["synchronous_power_factor"] = json!(0.8);
    }
}

/// The general lighting presets in `DEFAULT_LOADS` and their Table 2.20.2.3 occupancy.
const OCCUPANCY_PRESETS: [(&str, &str); 2] = [
    ("Dwelling Unit", occupancies::DWELLING),
    ("Office Buildings", occupancies::OFFICES),
];

/// The preset name of a load stored as "<quantity> - <description>": the segment after
/// the first separator.
fn preset_name(load: &Value) -> Option<&str> {
    load["load_description"]
        .as_str()
        .and_then(|text| text.split(" - ").nth(1))
}

/// Revision 4: a general lighting load named after an occupancy preset gets that
/// occupancy, whose Table 2.20.2.3 unit load is its minimum (2.20.2.3).
fn occupancy(node: &mut Value) {
    let load = &node["load_data"];
    if load["load_type"] != load_types::GENERAL_LIGHTING || num::is_set(&load["occupancy"]) {
        return;
    }
    if let Some((_, occupancy)) = OCCUPANCY_PRESETS
        .iter()
        .find(|(preset, _)| Some(*preset) == preset_name(load))
    {
        node["load_data"]["occupancy"] = json!(occupancy);
    }
}

/// The lighting presets once named in watts, and their names in VA (2.20.2.5(D)).
const LIGHTING_PRESETS: [(&str, &str); 2] = [
    ("Lighting Outlet (50W)", "Lighting Outlet (50 VA)"),
    ("Lighting Outlet (100W)", "Lighting Outlet (100 VA)"),
];

/// Revision 4: a default lighting load takes its preset's name in VA; a custom load
/// keeps the name the user typed.
fn lighting_preset(node: &mut Value) {
    let load = &node["load_data"];
    if load["config_preference"] != "DEFAULT" {
        return;
    }
    let Some(description) = load["load_description"].as_str() else {
        return;
    };
    if let Some((old, new)) = LIGHTING_PRESETS
        .iter()
        .find(|(old, _)| preset_name(load) == Some(*old))
    {
        node["load_data"]["load_description"] = json!(description.replacen(old, new, 1));
    }
}

/// Revision 3: a breaker saved with fewer poles than its circuit's ungrounded conductors
/// gets one on each (PEC 2017 2.40.1.15(A), (B)), which edits now require.
fn enough_poles(node: &mut Value, system_phase: Option<&str>) {
    let Some(poles) = node["pole"]
        .as_str()
        .and_then(|pole| pole.parse::<u8>().ok())
    else {
        return;
    };
    let Ok(parsed) = Node::deserialize(&*node) else {
        return;
    };
    let least = crate::phases::min_poles(&parsed, system_phase);
    if poles < least {
        node["pole"] = json!(least.to_string());
    }
}

/// Once per revision: brings the file's nodes up to `PEC_2017_REVISION` and records it.
fn pec_2017_sizing(nodes: &mut [Value], root: usize) {
    let revision = revision_of(&nodes[root]);
    if revision >= PEC_2017_REVISION {
        return;
    }
    set(
        &mut nodes[root],
        "highest_unit_form",
        "pec_2017_sizing",
        json!(true),
    );
    set(
        &mut nodes[root],
        "highest_unit_form",
        "pec_2017_revision",
        json!(PEC_2017_REVISION),
    );
    let system_phase = nodes[root]["highest_unit_form"]["phase"]
        .as_str()
        .map(str::to_owned);
    for (index, node) in nodes.iter_mut().enumerate() {
        if index == root {
            continue;
        }
        if revision < 3 {
            enough_poles(node, system_phase.as_deref());
        }
        if revision < 4 {
            occupancy(node);
            lighting_preset(node);
        }
        if revision < 1 {
            let size = node["overrided_conduit_size"].as_f64();
            if let Some((_, trade)) = LEGACY_CONDUIT_SIZES
                .iter()
                .find(|(old, _)| Some(*old) == size)
            {
                node["overrided_conduit_size"] = json!(trade);
            }
        }
        if revision < 2 {
            dwelling_circuit(node);
        }
        if revision < 5 {
            dryer(node);
        }
        if revision < 6 {
            synchronous_power_factor(node);
        }
        if revision < 7 {
            drop_terminal_temperature(node);
        }
    }
}
