//! Equipment its own PEC 2017 article sizes (`load_data.equipment`), through the load schedule.

use heda_core::load_schedule::LoadRow;
use heda_core::model::load_types::*;
use heda_core::session::Session;
use serde_json::{json, Value};

/// A load of `load_type`, `varies` each, as `equipment`, on a 400Y/230 V feeder supply.
fn row(load_type: &str, varies: f64, equipment: &str) -> LoadRow {
    row_of(load_type, varies, equipment, true)
}

/// `row`, continuous or not (2.10.2.3(A)).
fn row_of(load_type: &str, varies: f64, equipment: &str, continuous: bool) -> LoadRow {
    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 3,
            "load_data": { "load_type": load_type, "quantity": 1, "varies": varies,
                "continuous": continuous, "equipment": equipment } }),
    ];
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap().rows["L"].clone()
}

/// PEC 2017 4.40.3.2(A) (PDF p. 400, printed 377): the branch breaker of a hermetic
/// refrigerant motor-compressor is at most 175 % of its rated-load current, raised to 225 %
/// only where that does not carry the starting current; its Exception: not required below
/// 15 A. 4.40.4.2: conductors at 125 % of the rated-load current.
#[test]
fn a_20_a_hermetic_compressor_takes_a_35_a_breaker_4_40_3_2_a() {
    let compressor = row(THREE_P_MOTOR_RATED_CURRENT, 20.0, "hermetic_compressor");
    // 20 A × 175 % = 35 A, a standard rating (a motor would take 250 %: 50 A).
    assert_eq!(compressor.at, 35.0);
    // 25 A at the 60 °C terminations: 5.5 mm² (30 A).
    assert_eq!(compressor.conductor_size, 5.5);
    let note = compressor.breaker_warning.unwrap();
    assert!(
        note.contains("4.40.3.2(A)") && note.contains("45 A"),
        "{note}"
    );
}

#[test]
fn a_small_hermetic_compressor_keeps_15_a_4_40_3_2_a_exception() {
    // 6 A × 175 % = 10.5 A, under the 15 A the Exception does not require going below.
    assert_eq!(
        row(THREE_P_MOTOR_RATED_CURRENT, 6.0, "hermetic_compressor").at,
        15.0
    );
    // 22 A × 175 % = 38.5 A: the largest standard rating not over it, 35 A.
    assert_eq!(
        row(THREE_P_MOTOR_RATED_CURRENT, 22.0, "hermetic_compressor").at,
        35.0
    );
}

#[test]
fn a_motor_kind_on_a_load_that_is_no_motor_changes_nothing() {
    let plain = row(THREE_P_EQUIPMENT, 13856.0, "");
    assert_eq!(
        row(THREE_P_EQUIPMENT, 13856.0, "hermetic_compressor"),
        plain
    );
}

/// PEC 2017 4.60.1.8(A) (PDF p. 416, printed 393): capacitor circuit conductors carry no less
/// than 135 % of the capacitor's rated current; (B): its overcurrent device as low as practicable.
#[test]
fn a_40_a_capacitor_has_conductors_for_54_a_4_60_1_8_a() {
    // 40 A at 400 V three-phase: 40 × 400 × 1.732 = 27 712 VA.
    for continuous in [true, false] {
        let capacitor = row_of(THREE_P_EQUIPMENT, 27712.0, "capacitor", continuous);
        // 54 A at the 60 °C terminations: 14 mm² (55 A); as equipment, 40 A needs only 8 mm².
        assert_eq!(capacitor.conductor_size, 14.0, "continuous {continuous}");
        let note = capacitor.breaker_warning.unwrap();
        assert!(note.contains("4.60.1.8(B)"), "{note}");
    }
}
