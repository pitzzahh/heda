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

/// A wye motor's current comes back as VA ÷ (400 × 1.732), a hair off the table value, so
/// 250 % of it must still land on the standard rating it equals (PEC 2017 Table 4.30.4.2,
/// PDF p. 379, printed 356; 4.30.4.2(C)(1) Exception No. 1 takes the next rating only where
/// the percentage is not a standard one). Full-load currents from Table 4.30.14.4, 400 V
/// (PDF p. 395, printed 372).
mod wye_breaker_on_a_standard_rating_pec_2017_4_30_4_2_c_1 {
    use super::*;

    /// The breakers of a motor circuit and of panel P feeding it alone, 400Y/230 V.
    fn wye(load_type: &str, quantity: f64, flc: f64, motor_type: Option<&str>) -> (f64, f64) {
        let mut data = json!({ "load_type": load_type, "quantity": quantity, "varies": flc });
        if let Some(motor_type) = motor_type {
            data["motor_type"] = json!(motor_type);
        }
        let nodes: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
            json!({ "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 3,
                "panel_data": { "name": "P", "phase": "three_phase_wye", "ambient_temperature": 30 } }),
            json!({ "id": "M", "node_type": "load", "parent_id": "P", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 3, "load_data": data }),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        (all.rows["M"].at, all.rows["P"].at)
    }

    #[test]
    fn a_7_5_hp_motor_at_14_a_takes_35_a() {
        // 14 A × 250 % = 35 A, a standard rating; its feeder alone takes the same 35 A
        // (4.30.5.2(A)).
        assert_eq!(
            wye(THREE_P_MOTOR_HORSE_POWER, 1.0, 14.0, None),
            (35.0, 35.0)
        );
    }

    #[test]
    fn a_25_hp_motor_at_44_a_takes_110_a() {
        assert_eq!(wye(THREE_P_MOTOR_HORSE_POWER, 1.0, 44.0, None).0, 110.0);
    }

    #[test]
    fn a_150_hp_motor_at_240_a_takes_600_a() {
        assert_eq!(wye(THREE_P_MOTOR_HORSE_POWER, 1.0, 240.0, None).0, 600.0);
    }

    #[test]
    fn two_14_a_motors_on_one_circuit_take_45_a_and_their_feeder_50_a() {
        // Circuit N: 35 A for one plus the other's 14 A (4.30.4.3(C)(4)) = 49 A, the
        // largest rating within it: 45 A. Feeder P of N and a third 14 A motor M (4.30.5.2(A)):
        // 45 A + 14 A = 59 A, not below the 4.30.2.4 load 45.5 A: 50 A.
        let motor = |id: &str, circuit: f64, quantity: f64| {
            json!({ "id": id, "node_type": "load", "parent_id": "P", "circuit_number": circuit,
                "conductor_sets": 1, "conductor_qty": 3,
                "load_data": { "load_type": THREE_P_MOTOR_RATED_CURRENT, "quantity": quantity, "varies": 14 } })
        };
        let nodes: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
            json!({ "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 3,
                "panel_data": { "name": "P", "phase": "three_phase_wye", "ambient_temperature": 30 } }),
            motor("M", 1.0, 1.0),
            motor("N", 2.0, 2.0),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        let at = |id: &str| all.rows[id].at;
        assert_eq!((at("M"), at("N"), at("P")), (35.0, 45.0, 50.0));
    }

    #[test]
    fn a_wound_rotor_motor_at_30_a_takes_45_a() {
        // 30 A × 150 % = 45 A.
        assert_eq!(
            wye(THREE_P_MOTOR_RATED_CURRENT, 1.0, 30.0, Some(WOUND_ROTOR)).0,
            45.0
        );
    }

    #[test]
    fn a_low_speed_synchronous_motor_at_7_5_a_takes_15_a() {
        // 7.5 A × 200 % = 15 A (footnote 3).
        assert_eq!(
            wye(
                THREE_P_MOTOR_RATED_CURRENT,
                1.0,
                7.5,
                Some(LOW_SPEED_SYNCHRONOUS)
            )
            .0,
            15.0
        );
    }
}

/// PEC 2017 Table 4.30.14.4 (PDF p. 395, printed 372) gives synchronous-type, unity power
/// factor motors their own 230 V column, 25 to 200 hp (no 400 V column); 4.30.1.6(A)(1)
/// sizes on the table value. Table 4.30.4.2 footnote 3: 200 % for a low-speed one.
/// Footnote 1 (same page): "For 90 and 80 percent power factor, the figures shall be
/// multiplied by 1.1 and 1.25, respectively"; heda takes 80 % unless told otherwise.
mod synchronous_flc_pec_2017_table_4_30_14_4 {
    use super::*;

    /// A 25 hp low-speed synchronous motor picked by horsepower (the picker stores the
    /// induction column's current in `varies`), on `phase`, at 80 % power factor.
    fn row(phase: &str, induction_flc: f64) -> (f64, f64, Option<String>) {
        row_at(phase, induction_flc, None)
    }

    /// `row` at `power_factor` (absent: none stored).
    fn row_at(
        phase: &str,
        induction_flc: f64,
        power_factor: Option<f64>,
    ) -> (f64, f64, Option<String>) {
        let mut data = json!({ "load_type": THREE_P_MOTOR_HORSE_POWER, "quantity": 1,
            "varies": induction_flc, "horsepower": "25", "motor_type": LOW_SPEED_SYNCHRONOUS });
        if let Some(pf) = power_factor {
            data["synchronous_power_factor"] = json!(pf);
        }
        let nodes: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": phase, "is_service": false } }),
            json!({ "id": "M", "node_type": "load", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 3,
                "load_data": data }),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        let row = &all.rows["M"];
        (row.current, row.at, row.breaker_warning.clone())
    }

    #[test]
    fn a_25_hp_synchronous_motor_at_230_v_unity_takes_53_a_and_110_a() {
        // 53 A, not the induction 68 A; 200 % = 106 A → 110 A (Exception No. 1), not 150 A.
        assert_eq!(
            row_at("three_phase_delta", 68.0, Some(1.0)),
            (53.0, 110.0, None)
        );
    }

    #[test]
    fn a_25_hp_synchronous_motor_at_80_percent_power_factor_takes_66_25_a_and_150_a() {
        // 53 A × 1.25 = 66.25 A; 200 % = 132.5 A → 150 A (Exception No. 1). Also when no
        // power factor is stored: 80 % draws the most current.
        for pf in [Some(0.8), None] {
            assert_eq!(
                row_at("three_phase_delta", 68.0, pf),
                (66.25, 150.0, None),
                "{pf:?}"
            );
        }
    }

    #[test]
    fn a_25_hp_synchronous_motor_at_90_percent_power_factor_takes_58_3_a() {
        // 53 A × 1.1 = 58.3 A; 200 % = 116.6 A → 125 A.
        assert_eq!(
            row_at("three_phase_delta", 68.0, Some(0.9)),
            (58.3, 125.0, None)
        );
    }

    #[test]
    fn a_synchronous_motor_at_400_v_is_flagged() {
        // No 400 V synchronous column: heda keeps the induction 44 A and says so.
        let (current, _, warning) = row("three_phase_wye", 44.0);
        assert_eq!(current, 44.0);
        assert!(warning.is_some_and(|w| w.contains("4.30.14.4")));
    }
}
