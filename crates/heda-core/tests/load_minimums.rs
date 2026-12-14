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
    assert_eq!(warning(lighting("L", "stores", 100.0, 24.0)), None);
    assert_eq!(warning(lighting("L", "warehouses", 100.0, 2.0)), None);
    // A load without an occupancy has no table row to check.
    assert_eq!(warning(load("L", "general_lighting", 100.0, 10.0)), None);
}

fn outlet(id: &str, quantity: f64, varies: f64) -> Value {
    load(id, "convenience_outlet", quantity, varies)
}

#[test]
fn a_receptacle_outlet_is_at_least_180_va_a_yoke_2_20_2_5_i() {
    // 2.20.2.5(I): "not less than 180 volt-amperes for each single or for each multiple
    // receptacle on one yoke".
    let low = warning(outlet("R", 4.0, 100.0)).unwrap();
    assert!(
        low.contains("2.20.2.5(I)") && low.contains("180 VA"),
        "{low}"
    );
    assert_eq!(warning(outlet("R", 4.0, 180.0)), None);
    // A 4-gang outlet at 90 VA a receptacle is 360 VA.
    assert_eq!(warning(outlet("R", 1.0, 360.0)), None);
}

#[test]
fn dwelling_receptacles_take_no_180_va_floor_2_20_2_5_j() {
    // 2.20.2.5(J)(1): a dwelling's general-use receptacles are in its 24 VA/m²; (J)(1)
    // names the 2.10.1.11(C)(3) bathroom circuit, which heda presets at 0 VA.
    let mut bathroom = outlet("R", 2.0, 0.0);
    bathroom["load_data"]["dwelling_circuit"] = json!("bathroom");
    assert_eq!(warning(bathroom), None);
    let found = warnings(vec![
        lighting("L", "dwelling", 100.0, 24.0),
        outlet("R", 4.0, 0.0),
    ]);
    assert_eq!(found[1].1, None);
}

#[test]
fn dwelling_receptacles_next_to_its_24_va_m2_count_twice_2_20_2_5_j_1() {
    // 2.20.2.5(J)(1): all general-use receptacle outlets of 20 A or less are in the
    // dwelling's general lighting load; "No additional load calculations shall be required."
    let mut small_appliance = outlet("SA", 1.0, 1500.0);
    small_appliance["load_data"]["dwelling_circuit"] = json!("small_appliance");
    // A 5000 VA dryer receptacle is on a 30 A circuit, past (J)(1)'s 20 A.
    let dryer = outlet("D", 1.0, 5000.0);
    let found = warnings(vec![
        lighting("L", "dwelling", 100.0, 24.0),
        outlet("R", 4.0, 180.0),
        small_appliance,
        dryer,
    ]);
    let twice = found[1].1.as_deref().unwrap();
    assert!(twice.contains("2.20.2.5(J)(1)"), "{twice}");
    assert_eq!(found[2].1, None);
    assert_eq!(found[3].1, None);
    // Without the dwelling's lighting load on the panel nothing counts them twice.
    assert_eq!(warning(outlet("R", 4.0, 180.0)), None);
}

/// A shop-house panel: dwelling lighting beside a store's. (J)(1) counts a dwelling's
/// receptacles in its lighting load, but the store's receptacles are their own required
/// load, so the warning fires only when every lighting row is dwelling or hotel.
#[test]
fn a_mixed_panel_takes_no_j1_warning_on_its_store_receptacles() {
    let found = warnings(vec![
        lighting("D", "dwelling", 60.0, 24.0),
        lighting("S", "stores", 40.0, 24.0),
        outlet("R", 6.0, 180.0),
    ]);
    assert_eq!(found[2].1, None);
}

#[test]
fn an_office_takes_at_least_11_va_m2_of_receptacles_2_20_2_5_k() {
    // 2.20.2.5(K): the receptacle load of banks and office buildings is the larger of
    // 180 VA an outlet (I) and 11 VA/m². 200 m² × 11 = 2200 VA; ten outlets give 1800.
    let found = warnings(vec![
        lighting("L", "offices", 200.0, 28.0),
        outlet("R", 10.0, 180.0),
    ]);
    let low = found[0].1.as_deref().unwrap();
    assert!(
        low.contains("2.20.2.5(K)") && low.contains("2200 VA"),
        "{low}"
    );
    // Thirteen outlets give 2340 VA.
    let found = warnings(vec![
        lighting("L", "banks", 200.0, 28.0),
        outlet("R", 13.0, 180.0),
    ]);
    assert_eq!(found[0].1, None);
}
