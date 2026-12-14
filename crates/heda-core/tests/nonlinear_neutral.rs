//! A panel of mostly nonlinear loads, PEC 2017 3.10.2.6(B)(5)(c) (PDF p. 193, printed 170):
//! "On a 4-wire, 3-phase wye circuit where the major portion of the load consists of
//! nonlinear loads, harmonic currents are present in the neutral conductor; the neutral
//! conductor shall therefore be considered a current-carrying conductor."

use heda_core::session::Session;
use serde_json::{json, Value};

/// A 400Y/230 V feeder on four wires to a panel of three 16 560 VA continuous lighting
/// circuits (72 A each), circuits 1 and 2 on phase A: 144 A × 125 % = 180 A, a 200 A main;
/// `nonlinear` or not.
fn feeder(nonlinear: Option<bool>) -> (f64, f64) {
    let mut panel_data =
        json!({ "name": "F", "phase": "three_phase_wye", "ambient_temperature": 30 });
    if let Some(flag) = nonlinear {
        panel_data["nonlinear_loads"] = json!(flag);
    }
    let mut nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({ "id": "F", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 4, "panel_data": panel_data }),
    ];
    for i in 0..3 {
        nodes.push(
            json!({ "id": format!("led{i}"), "node_type": "load", "parent_id": "F",
            "circuit_number": 1 + i, "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 16560,
                "continuous": true } }),
        );
    }
    let mut session = Session::default();
    let row = &session.open(json!({}), nodes).unwrap().rows["F"];
    (row.at, row.conductor_size)
}

#[test]
fn a_nonlinear_wye_feeder_counts_its_neutral_3_10_2_6_b_5_c() {
    // Three current-carrying conductors, no adjustment: 180 A at the 75 °C terminations of
    // a circuit over 100 A, 80 mm² (190 A).
    assert_eq!(feeder(None), (200.0, 80.0));
    assert_eq!(feeder(Some(false)), (200.0, 80.0));
    // Four: Table 3.10.2.6(B)(3)(a) (PDF p. 195) 80 %; 80 mm² THHN 205 A × 0.8 = 164 A is
    // short, 100 mm² 240 A × 0.8 = 192 A carries it.
    assert_eq!(feeder(Some(true)), (200.0, 100.0));
}
