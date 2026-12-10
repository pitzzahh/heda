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
    // at 60 °C, 1.10.1.15(C)(1)). At 30 + 33 = 63 °C, Table 3.10.2.6(B)(2)(a) row 61-65
    // gives THHN's 90 °C column 0.65: 3.5 mm² is 30 × 0.65 = 19.5 A, under 20 A; 5.5 mm²
    // is 40 × 0.65 = 26 A.
    assert_eq!(rows(false), (3.5, 3.5));
    assert_eq!(rows(true), (5.5, 5.5));
}

/// PEC 2017 3.0.1.9 (PDF p. 182, printed 159): "Where raceways are installed in wet locations
/// abovegrade, the interior of these raceways shall be considered to be a wet location",
/// and its conductors comply with 3.10.2.1(C) (PDF p. 189, printed 166), whose types are
/// TW, THWN, THWN-2 and the like, not THHN; Table 3.10.3.1(A) (PDF p. 214) gives THHN "Dry
/// and damp locations". A rooftop raceway in sunlight is "exposed to weather", wet by
/// Article 1.1's "Location, Wet" (PDF p. 33).
#[test]
fn thhn_in_a_rooftop_raceway_is_flagged_3_0_1_9() {
    let open = |insulation: &str| {
        let nodes: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
            json!({
                "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 2, "conductor_insulation": insulation,
                "panel_data": { "name": "P", "phase": "one_phase", "ambient_temperature": 30,
                    "near_roof": true }
            }),
            json!({
                "id": "L", "node_type": "load", "parent_id": "P", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 2, "conductor_insulation": insulation,
                "load_data": { "load_type": "convenience_outlet", "quantity": 1, "varies": 4600,
                    "continuous": false, "ambient_temperature": 30, "near_roof": true }
            }),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        (
            all.rows["L"].conductor_warning.clone(),
            all.rows["P"].conductor_warning.clone(),
        )
    };
    let (load, panel) = open("THHN-Cu");
    for warning in [load, panel] {
        assert!(warning.is_some_and(|w| w.contains("3.0.1.9") && w.contains("3.10.2.1(C)")));
    }
    for insulation in ["THWN-2-Cu", "THWN-Cu"] {
        assert_eq!(open(insulation), (None, None), "{insulation}");
    }
    // TW is wet-rated too, but its 60 °C column of Table 3.10.2.6(B)(2)(a) ends at 55 °C:
    // at 30 + 33 = 63 °C it fits no size, and says that instead.
    let (load, panel) = open("TW-Cu");
    for warning in [load, panel] {
        assert!(warning.is_some_and(|w| !w.contains("3.0.1.9") && w.contains("63 °C")));
    }
}
