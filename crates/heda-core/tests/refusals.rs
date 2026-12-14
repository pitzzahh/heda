//! Every "-" the load schedule shows says why, through the row's warnings: past the last
//! conductor of PEC 2017 Table 3.10.2.6(B)(16) on one set (PDF p. 197, printed 174), past
//! the end of the ambient correction Table 3.10.2.6(B)(2)(a) (PDF p. 193, printed 170),
//! rooftop adder included, and past the last standard rating of Table 2.40.1.6(A) (PDF
//! p. 109, printed 86).

use heda_core::load_schedule::LoadRow;
use heda_core::session::Session;
use serde_json::{json, Value};

/// One 400Y/230 V panel "P" holding one three-phase load "L" of `va`, `continuous`, both
/// at `ambient` °C and `near_roof`, on `sets` sets of `insulation`.
fn rows(va: f64, continuous: bool, ambient: f64, near_roof: bool, sets: f64) -> (LoadRow, LoadRow) {
    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({
            "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": sets, "conductor_qty": 4, "conductor_insulation": "THWN-2-Cu",
            "panel_data": { "name": "P", "phase": "three_phase_wye",
                "ambient_temperature": ambient, "near_roof": near_roof }
        }),
        json!({
            "id": "L", "node_type": "load", "parent_id": "P", "circuit_number": 1,
            "conductor_sets": sets, "conductor_qty": 3, "conductor_insulation": "THWN-2-Cu",
            "load_data": { "load_type": "three_phase_equipment", "quantity": 1, "varies": va,
                "continuous": continuous, "ambient_temperature": ambient,
                "near_roof": near_roof }
        }),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    (all.rows["L"].clone(), all.rows["P"].clone())
}

fn says(warning: &Option<String>, clause: &str) -> bool {
    warning.as_deref().is_some_and(|w| w.contains(clause))
}

#[test]
fn no_conductor_on_one_set_suggests_parallel_sets_3_10_2_1_h() {
    // 450 000 VA / (400 × 1.732) = 649.5 A, noncontinuous: a 700 A breaker (2.40.1.4(B)),
    // conductors of 649.5 A at 75 °C (1.10.1.15(C)(1)(b)); 500 mm² carries 530 A, the last.
    let (load, panel) = rows(450_000.0, false, 30.0, false, 1.0);
    for row in [&load, &panel] {
        assert_eq!(row.conductor_size, -1.0);
        assert!(
            says(&row.conductor_warning, "Table 3.10.2.6(B)(16)"),
            "{:?}",
            row.conductor_warning
        );
        assert!(says(&row.conductor_warning, "3.10.2.1(H)"));
    }
    // On two sets it fits, and says nothing.
    let (load, _) = rows(450_000.0, false, 30.0, false, 2.0);
    assert!(load.conductor_size > 0.0);
    assert_eq!(load.conductor_warning, None);
}

#[test]
fn an_ambient_past_the_correction_table_says_so_3_10_2_6_b_2_a() {
    // 60 °C + the rooftop 33 °C (3.10.2.6(B)(3)(c)) = 93 °C, past the table's 81-85 °C row.
    let (load, panel) = rows(4_000.0, false, 60.0, true, 1.0);
    for row in [&load, &panel] {
        assert_eq!(row.conductor_size, -1.0);
        assert!(
            says(&row.conductor_warning, "Table 3.10.2.6(B)(2)(a)"),
            "{:?}",
            row.conductor_warning
        );
        assert!(says(&row.conductor_warning, "93 °C"));
    }
    // 86 °C without a roof: past it too.
    let (load, _) = rows(4_000.0, false, 86.0, false, 1.0);
    assert!(says(&load.conductor_warning, "86 °C"));
    // 85 °C is the last row: THWN-2 (90 °C) 0.29, sized.
    let (load, _) = rows(4_000.0, false, 85.0, false, 1.0);
    assert!(load.conductor_size > 0.0);
}

#[test]
fn a_breaker_past_6000_a_says_so_table_2_40_1_6_a() {
    // 3 464 000 VA / (400 × 1.732) = 5 000 A, continuous: 6 250 A at 125 % (2.10.2.3(A)),
    // past 6 000 A, the table's last standard rating.
    let (load, panel) = rows(3_464_000.0, true, 30.0, false, 10.0);
    for row in [&load, &panel] {
        assert_eq!(row.at, 0.0);
        assert!(
            says(&row.breaker_warning, "Table 2.40.1.6(A)"),
            "{:?}",
            row.breaker_warning
        );
        assert!(says(&row.breaker_warning, "6000 A"));
    }
    // No breaker, no conductor: the breaker's warning is the reason, not a second one.
    assert_eq!(load.conductor_warning, None);
}
