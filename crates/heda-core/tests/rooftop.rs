//! PEC 2017 3.10.2.6(B)(3)(c) (rendered PDF p. 193): a raceway or cable in direct
//! sunlight less than 23 mm above a roof takes a 33 °C adder on its ambient, on branch
//! circuits and feeders as on the solar dc wiring.

use heda_core::session::Session;
use serde_json::{json, Value};

fn rows(near_roof: bool) -> (f64, f64) {
    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
        json!({
            "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2, "conductor_insulation": "THHN-Cu",
            "panel_data": { "name": "P", "phase": "one_phase", "ambient_temperature": 30,
                "near_roof": near_roof }
        }),
        json!({
            "id": "L", "node_type": "load", "parent_id": "P", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2, "conductor_insulation": "THHN-Cu",
            "load_data": { "load_type": "convenience_outlet", "quantity": 1, "varies": 4600,
                "continuous": false, "ambient_temperature": 30, "near_roof": near_roof }
        }),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    (all.rows["L"].conductor_size, all.rows["P"].conductor_size)
}

#[test]
fn a_rooftop_raceway_adds_33_c_to_branch_circuits_and_feeders() {
    // 4600 VA / 230 V = 20 A on a 20 A breaker, both circuits. At 30 °C: 3.5 mm² (20 A
    // at 60 °C, 1.10.1.14(C)(1)). At 30 + 33 = 63 °C, Table 3.10.2.6(B)(2)(a) row 61-65
    // gives THHN's 90 °C column 0.65: 3.5 mm² is 30 × 0.65 = 19.5 A, under 20 A; 5.5 mm²
    // is 40 × 0.65 = 26 A.
    assert_eq!(rows(false), (3.5, 3.5));
    assert_eq!(rows(true), (5.5, 5.5));
}
