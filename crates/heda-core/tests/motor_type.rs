//! A three-phase motor's type, PEC 2017 Table 4.30.4.2 (PDF p.379) and 1.10.1.15(C)(1)(a)(4)
//! (PDF p.45), through the load schedule.

use heda_core::model::load_types::*;
use heda_core::model::motor_types::*;
use heda_core::session::Session;
use serde_json::{json, Value};

/// A 34 A motor, one set of THHN on a 400Y/230 V system, of `motor_type` (absent: none).
fn row(load_type: &str, motor_type: Option<&str>) -> (f64, f64) {
    let mut data = json!({ "load_type": load_type, "quantity": 1, "varies": 34 });
    if let Some(motor_type) = motor_type {
        data["motor_type"] = json!(motor_type);
    }
    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({ "id": "M", "node_type": "load", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 3, "load_data": data }),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    let row = &all.rows["M"];
    (row.at, row.conductor_size)
}

#[test]
fn an_untyped_motor_keeps_the_squirrel_cage_sizing() {
    // 34 A × 250 % = 85 A → 90 A; 42.5 A at the 60 °C terminations of a ≤ 100 A circuit: 14 mm².
    assert_eq!(row(THREE_P_MOTOR_RATED_CURRENT, None), (90.0, 14.0));
}

#[test]
fn a_wound_rotor_motor_takes_150_percent() {
    // 34 A × 150 % = 51 A → 60 A.
    assert_eq!(
        row(THREE_P_MOTOR_RATED_CURRENT, Some(WOUND_ROTOR)),
        (60.0, 14.0)
    );
}

#[test]
fn a_design_letter_motor_terminates_at_75_c() {
    // 42.5 A at 75 °C: 8.0 mm² (50 A).
    for design in [DESIGN_B, DESIGN_B_ENERGY_EFFICIENT, DESIGN_C, DESIGN_D] {
        assert_eq!(
            row(THREE_P_MOTOR_RATED_CURRENT, Some(design)),
            (90.0, 8.0),
            "{design}"
        );
    }
}

#[test]
fn only_a_three_phase_motor_has_a_type() {
    // Wound-rotor and design letters B, C, D are polyphase (Table 4.30.4.2 "AC polyphase
    // motors other than wound-rotor"; Table 4.30.14.5(B) "Polyphase Design B, C, and D"):
    // a single-phase motor keeps 250 % and 60 °C whatever is stored.
    assert_eq!(
        row(ONE_P_MOTOR_RATED_CURRENT, Some(WOUND_ROTOR)),
        row(ONE_P_MOTOR_RATED_CURRENT, None)
    );
    assert_eq!(
        row(ONE_P_MOTOR_RATED_CURRENT, Some(DESIGN_B)),
        row(ONE_P_MOTOR_RATED_CURRENT, None)
    );
}

/// PEC 2017 Table 4.30.4.2 footnote 3 (PDF p. 379, printed 356): "Synchronous motors of the
/// low-torque, low-speed type (usually 450 rpm or lower) ... that start unloaded, do not
/// require a fuse rating or circuit-breaker setting in excess of 200 percent of full-load
/// current."
#[test]
fn a_low_speed_synchronous_motor_takes_200_percent() {
    // 34 A × 200 % = 68 A → 70 A (Exception No. 1's next rating up); 14 mm² as before.
    assert_eq!(
        row(THREE_P_MOTOR_RATED_CURRENT, Some(LOW_SPEED_SYNCHRONOUS)),
        (70.0, 14.0)
    );
}
