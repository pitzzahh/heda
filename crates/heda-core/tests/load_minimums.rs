//! The least loads of PEC 2017 Article 2.20 Part II (2.20.2.3, 2.20.2.5), which a load
//! schedule row warns about when its load is below them.

use heda_core::session::Session;
use serde_json::{json, Value};

fn nodes(loads: Vec<Value>) -> Vec<Value> {
    let mut nodes = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
        json!({
            "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "panel_data": { "name": "P", "phase": "one_phase", "ambient_temperature": 30 }
        }),
    ];
    nodes.extend(loads);
    nodes
}

fn load(id: &str, load_type: &str, quantity: f64, varies: f64) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": "P", "conductor_sets": 1,
        "conductor_qty": 2,
        "load_data": { "load_type": load_type, "quantity": quantity, "varies": varies,
            "continuous": true }
    })
}

fn lighting(id: &str, occupancy: &str, area: f64, unit_load: f64) -> Value {
    let mut node = load(id, "general_lighting", area, unit_load);
    node["load_data"]["occupancy"] = json!(occupancy);
    node
}

fn warnings(loads: Vec<Value>) -> Vec<(String, Option<String>)> {
    let ids: Vec<String> = loads
        .iter()
        .map(|load| load["id"].as_str().unwrap().to_owned())
        .collect();
    let mut session = Session::default();
    let all = session.open(json!({}), nodes(loads)).unwrap();
    ids.into_iter()
        .map(|id| {
            let warning = all.rows[&id].load_warning.clone();
            (id, warning)
        })
        .collect()
}

fn warning(load: Value) -> Option<String> {
    warnings(vec![load]).remove(0).1
}

#[test]
fn table_2_20_2_3_unit_loads_are_the_minimum_lighting_load() {
    // 2.20.2.3: "A unit load of not less than that specified in Table 2.20.2.3 ... shall
    // constitute the minimum lighting load": office buildings 28 VA/m², warehouses 2.
    let office = warning(lighting("L", "offices", 100.0, 10.0)).unwrap();
    assert!(
        office.contains("Table 2.20.2.3") && office.contains("28 VA/m²"),
        "{office}"
    );
    assert_eq!(warning(lighting("L", "offices", 100.0, 28.0)), None);
    assert_eq!(warning(lighting("L", "warehouses", 100.0, 2.0)), None);
    // A load without an occupancy has no table row to check.
    assert_eq!(warning(load("L", "general_lighting", 100.0, 10.0)), None);
}
