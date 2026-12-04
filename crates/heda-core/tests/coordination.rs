//! Selective coordination, PEC 2017 7.0.6.3, 7.1.4.3, 7.8.4.5 and 6.45.1.27 (#293).

use heda_core::coordination::{Status, System};
use heda_core::session::Session;
use serde_json::{json, Value};

fn root(form: Value) -> Value {
    json!({ "id": "root", "node_type": "root", "highest_unit_form": form })
}

fn panel(id: &str, parent: &str, at: f64, system: Option<&str>) -> Value {
    json!({
        "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2, "pole": "2", "length": 10,
        "conductor_insulation": "THHN-Cu", "conduit_type": "PVC", "overrided_at": at,
        "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30, "system": system }
    })
}

fn load(id: &str, parent: &str, at: f64) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2, "length": 10, "overrided_at": at,
        "load_data": { "load_description": id, "load_type": "lighting_load", "quantity": 1, "varies": 400 }
    })
}

fn study(nodes: Vec<Value>) -> Vec<(String, String, Status)> {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap();
    session
        .coordination()
        .into_iter()
        .map(|p| (p.upstream.id, p.downstream.id, p.status))
        .collect()
}

fn pair(up: &str, down: &str, status: Status) -> (String, String, Status) {
    (up.into(), down.into(), status)
}

/// MDP (200 AT) feeds the emergency panel EP (100 AT) and a normal panel LP (60 AT).
fn emergency_project(extra: Vec<Value>) -> Vec<Value> {
    let mut nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        panel("EP", "MDP", 100.0, Some("emergency")),
        load("e1", "EP", 20.0),
        load("e2", "EP", 20.0),
        panel("LP", "MDP", 60.0, None),
        load("l1", "LP", 20.0),
    ];
    nodes.extend(extra);
    nodes
}

#[test]
fn every_emergency_device_pairs_with_all_supply_side_devices_7_0_6_3() {
    use Status::NeedsDocumentation as Needs;
    assert_eq!(
        study(emergency_project(vec![])),
        [
            // EP's own device with MDP; then each branch with EP and with MDP.
            pair("MDP", "EP", Needs),
            pair("EP", "e1", Needs),
            pair("MDP", "e1", Needs),
            pair("EP", "e2", Needs),
            pair("MDP", "e2", Needs),
            // MDP's device is common to EP and the normal panel LP: 7.0.2.1(B)(5)(b)(ii).
            pair("MDP", "LP", Needs),
        ]
    );
}

/// PEC 2017 7.0.2.1(B)(5)(b)(ii) (PDF p.724): where feeders with overcurrent protection
/// supply emergency and other loads, "the over-current protection that is common to an
/// emergency system and any non-emergency system(s) is selectively coordinated with the
/// next downstream overcurrent protective device in the nonemergency system(s)". Only the
/// next device: LP's branch l1 is not paired with MDP; a panel that itself feeds an
/// emergency panel is common, not the non-emergency device, and pairs with its own.
#[test]
fn a_device_common_to_emergency_and_other_loads_coordinates_with_the_next_normal_one() {
    use Status::NeedsDocumentation as Needs;
    let pairs = |nodes| {
        study(nodes)
            .into_iter()
            .filter(|(_, down, _)| !down.starts_with('e') && down != "EP" && down != "EP2")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        pairs(emergency_project(vec![load("m1", "MDP", 30.0)])),
        [pair("MDP", "LP", Needs), pair("MDP", "m1", Needs)]
    );
    // LP also feeds an emergency panel EP2: LP is common, and its normal branch l1 pairs
    // with LP; MDP's next normal device is then only m1.
    let nodes = emergency_project(vec![
        panel("EP2", "LP", 30.0, Some("emergency")),
        load("m1", "MDP", 30.0),
    ]);
    assert_eq!(
        pairs(nodes),
        [pair("LP", "l1", Needs), pair("MDP", "m1", Needs)]
    );
    // Rated at or above the common device, the normal one cannot localize an overload.
    let pairs = study(emergency_project(vec![load("m1", "MDP", 200.0)]));
    assert!(pairs.contains(&pair("MDP", "m1", Status::NotSelective)));
    // The section the pair cites.
    let mut session = Session::default();
    session.open(json!({}), emergency_project(vec![])).unwrap();
    let lp = session
        .coordination()
        .into_iter()
        .find(|p| p.downstream.id == "LP")
        .unwrap();
    assert_eq!(
        (lp.system, lp.section),
        (System::Emergency, "7.0.2.1(B)(5)(b)(ii)")
    );
}

#[test]
fn the_engineers_documented_selection_settles_a_pair() {
    let mut nodes = emergency_project(vec![]);
    nodes[3]["coordination_reference"] = json!("  Maker X selectivity table, 2024 ed.  ");
    let documented = Status::Documented {
        reference: "Maker X selectivity table, 2024 ed.".into(),
    };
    let pairs = study(nodes);
    assert_eq!(pairs[1], pair("EP", "e1", documented.clone()));
    assert_eq!(pairs[2], pair("MDP", "e1", documented));
}

#[test]
fn a_downstream_device_rated_at_or_above_its_supply_side_one_is_not_selective() {
    // By the definition (Article 1.0), selectivity covers overloads: a 100 AT branch on a
    // 100 AT panel main cannot leave the main closed on an overload of the branch.
    let pairs = study(emergency_project(vec![load("big", "EP", 100.0)]));
    assert!(pairs.contains(&pair("EP", "big", Status::NotSelective)));
    assert!(pairs.contains(&pair("MDP", "big", Status::NeedsDocumentation)));
}

#[test]
fn devices_in_series_with_nothing_in_parallel_are_exempt() {
    // The Exception to 7.0.6.3: MDP feeds only EP, and EP only e1.
    let nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        panel("EP", "MDP", 100.0, Some("legally_required_standby")),
        load("e1", "EP", 20.0),
    ];
    assert_eq!(
        study(nodes),
        [
            pair("MDP", "EP", Status::Exempt),
            pair("EP", "e1", Status::Exempt),
            pair("MDP", "e1", Status::Exempt),
        ]
    );
}

#[test]
fn critical_operations_data_systems_have_no_series_exception_6_45_1_27() {
    let nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        panel("DP", "MDP", 100.0, Some("critical_operations_data")),
        load("rack", "DP", 20.0),
    ];
    let pairs = study(nodes);
    assert!(pairs
        .iter()
        .all(|(_, _, s)| *s == Status::NeedsDocumentation));
    assert_eq!(pairs.len(), 3);
}

#[test]
fn a_panel_marked_below_critical_operations_data_stays_under_6_45_1_27() {
    // MDP → DP (critical operations data) → EP (emergency) → e1, all in series: 7.0.6.3's
    // Exception would exempt them, but e1 is still part of DP's system, which has none.
    let mut session = Session::default();
    let nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        panel("DP", "MDP", 150.0, Some("critical_operations_data")),
        panel("EP", "DP", 100.0, Some("emergency")),
        load("e1", "EP", 20.0),
    ];
    session.open(json!({}), nodes).unwrap();
    let pairs = session.coordination();
    assert_eq!(pairs.len(), 6);
    for p in &pairs {
        assert_eq!(
            (p.system, p.section),
            (System::CriticalOperationsData, "6.45.1.27")
        );
        assert_eq!(p.status, Status::NeedsDocumentation);
    }
}

#[test]
fn the_nearest_marked_panel_names_the_system_otherwise() {
    // An emergency panel below a legally required standby one: both have the Exception,
    // and the circuit is cited under the panel that supplies it.
    let mut session = Session::default();
    let nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        panel("SP", "MDP", 150.0, Some("legally_required_standby")),
        panel("EP", "SP", 100.0, Some("emergency")),
        load("e1", "EP", 20.0),
    ];
    session.open(json!({}), nodes).unwrap();
    let e1 = session
        .coordination()
        .into_iter()
        .find(|p| p.downstream.id == "e1")
        .unwrap();
    assert_eq!(e1.section, "7.0.6.3");
}

#[test]
fn names_the_requiring_section_and_carries_the_available_fault_current() {
    let mut session = Session::default();
    let mut nodes = emergency_project(vec![]);
    nodes[0] = root(json!({
        "phase": "one_phase", "utility_sc_kva": 1_000_000,
        "transformer_kva": 100, "transformer_z_percent": 2.5
    }));
    nodes[2]["panel_data"]["system"] = json!("critical_operations_power");
    session.open(json!({}), nodes).unwrap();
    let faults = session.short_circuits();
    let pairs = session.coordination();
    let e1 = pairs.iter().find(|p| p.downstream.id == "e1").unwrap();
    assert_eq!(e1.system, System::CriticalOperationsPower);
    assert_eq!(e1.section, "7.8.4.5");
    let fault = |id: &str| faults.iter().find(|f| f.id == id).unwrap();
    // e1's breaker sits in EP, so the fault current at its line terminals (PEC 2017
    // 1.10.1.9) is EP's bus, not the far end of e1's 10 m run.
    let at_ep_bus = fault("e1").supply_fault_current;
    assert!(at_ep_bus.is_some());
    assert!(at_ep_bus > fault("e1").node_fault_current);
    assert_eq!(e1.available_fault_current, at_ep_bus);
    // EP's breaker protects its feeder, so it sits where the feeder receives its supply
    // (PEC 2017 2.40.2.1, PDF 110): the bus above, as the short-circuit study checks it,
    // not EP's own bus at the end of the feeder.
    let ep = pairs.iter().find(|p| p.downstream.id == "EP").unwrap();
    assert_eq!(ep.available_fault_current, fault("EP").supply_fault_current);
    assert!(fault("EP").supply_fault_current > fault("EP").node_fault_current);
}

#[test]
fn a_project_without_listed_systems_has_nothing_to_coordinate() {
    let nodes = vec![
        root(json!({ "phase": "one_phase" })),
        panel("MDP", "root", 200.0, None),
        load("l1", "MDP", 20.0),
    ];
    assert!(study(nodes).is_empty());
}
