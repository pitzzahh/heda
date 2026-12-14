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
    let note = compressor.breaker_note.unwrap();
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

/// The 225 % ceiling of 4.40.3.2(A) takes the same 15 A floor as the 175 % rule:
/// at 6 A rated-load, 225 % is 13.5 A, so heda's own 15 A breaker is no error, and
/// a 20 A override is past the 15 A ceiling.
#[test]
fn a_small_hermetic_compressor_breaker_note_keeps_the_15_a_exception_floor() {
    let small = row(THREE_P_MOTOR_RATED_CURRENT, 6.0, "hermetic_compressor");
    let note = small.breaker_note.unwrap();
    assert!(note.contains("15 A at most"), "{note}");
    assert!(!note.contains("may not exceed"), "{note}");

    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 3, "overrided_at": 20,
            "load_data": { "load_type": THREE_P_MOTOR_RATED_CURRENT, "quantity": 1, "varies": 6.0,
                "continuous": true, "equipment": "hermetic_compressor" } }),
    ];
    let mut session = Session::default();
    let overridden = session.open(json!({}), nodes).unwrap().rows["L"].clone();
    let note = overridden.breaker_warning.unwrap();
    assert!(
        note.contains("may not exceed") && note.contains("15 A at most"),
        "{note}"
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
        let note = capacitor.breaker_note.unwrap();
        assert!(note.contains("4.60.1.8(B)"), "{note}");
    }
}

/// PEC 2017 6.20.2.3(A) (PDF p. 623, printed 599): conductors supplying a single elevator
/// motor carry the percentage of its nameplate current from Table 4.30.2.2(E) (PDF p. 372):
/// intermittent duty elevators, continuous rated motor, 140 % (heda takes that column, the
/// largest of 85/85/90/140 %).
#[test]
fn a_66_a_elevator_motor_has_conductors_for_92_4_a_6_20_2_3_a() {
    let elevator = row(THREE_P_MOTOR_RATED_CURRENT, 66.0, "elevator");
    // 66 A × 140 % = 92.4 A; the breaker (66 × 250 % → 175 A) is over 100 A, so the 75 °C
    // column: 30 mm² (100 A). At a motor's 125 %, 82.5 A, it would be 22 mm².
    assert_eq!(elevator.conductor_size, 30.0);
    let note = elevator.conductor_note.unwrap();
    assert!(
        note.contains("6.20.2.3(A)") && note.contains("92.4 A"),
        "{note}"
    );
}

/// PEC 2017 6.30.2.2(A) (PDF p. 643, printed 619): an arc welder's overcurrent device is
/// rated at not more than 200 % of I1max; 6.30.2.1(A): the conductors carry I1eff, else the
/// rated primary current times the Table 6.30.2.1(A) duty-cycle factor (heda takes 100 %,
/// 1.0); 6.30.2.2(B): the device at most 200 % of the conductor ampacity.
#[test]
fn a_40_a_welder_takes_an_80_a_breaker_6_30_2_2_a() {
    // I1max 40 A at 400 V three-phase: 27 712 VA.
    let welder = row(THREE_P_EQUIPMENT, 27712.0, "welder");
    assert_eq!(welder.at, 80.0);
    // 40 A at the 60 °C terminations, which 80 A protects at 200 % (6.30.2.2(B)): 8 mm².
    assert_eq!(welder.conductor_size, 8.0);
    assert_eq!(welder.conductor_warning, None);
    let note = welder.breaker_note.unwrap();
    assert!(
        note.contains("6.30.2.2(A)") && note.contains("6.30.2.1(A)"),
        "{note}"
    );
    // 45 A × 200 % = 90 A, a standard rating; its conductors then carry 45 A: 14 mm².
    let welder = row(THREE_P_EQUIPMENT, 45.0 * 400.0 * 1.732, "welder");
    assert_eq!((welder.at, welder.conductor_size), (90.0, 14.0));
}

/// PEC 2017 6.95.1.4(B)(2)(a)(1) (PDF p. 716, printed 692): a fire pump's overcurrent device
/// carries the locked-rotor current indefinitely, which heda has no input for: no breaker
/// ("-", 0) and a warning, also on every main ahead of it, which heda sizes as a motor feeder.
#[test]
fn a_fire_pump_gets_no_breaker_and_its_mains_a_warning_6_95_1_4() {
    let nodes: Vec<Value> = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({ "id": "P1", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 4,
            "panel_data": { "name": "MDP", "phase": "three_phase_wye" } }),
        json!({ "id": "P2", "node_type": "panel", "parent_id": "P1", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 4,
            "panel_data": { "name": "FP", "phase": "three_phase_wye" } }),
        json!({ "id": "F", "node_type": "load", "parent_id": "P2", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 3,
            "load_data": { "load_type": THREE_P_MOTOR_RATED_CURRENT, "quantity": 1,
                "varies": 44, "equipment": "fire_pump" } }),
    ];
    let mut session = Session::default();
    let rows = session.open(json!({}), nodes).unwrap().rows;
    let pump = &rows["F"];
    assert_eq!(pump.at, 0.0);
    assert!(pump
        .breaker_warning
        .as_deref()
        .unwrap()
        .contains("6.95.1.4(B)(2)(a)(1)"));
    // 44 A × 125 % = 55 A: its conductors are still sized (14 mm²).
    assert_eq!(pump.conductor_size, 14.0);
    for main in ["P1", "P2"] {
        let main = &rows[main];
        // As a motor feeder (44 A × 250 % = 110 A).
        assert_eq!(main.at, 110.0);
        assert!(main
            .breaker_note
            .as_deref()
            .unwrap()
            .contains("6.95.1.4(B)(2)(a)(1)"));
        assert_eq!(main.breaker_warning, None);
    }
}

/// PEC 2017 6.60.1.6(A) (PDF p. 662, printed 638): an X-ray circuit's conductors and
/// device carry 50 % of the momentary rating or 100 % of the long-time rating, which heda
/// has no input for: no breaker, no conductor, and a warning.
#[test]
fn an_x_ray_unit_gets_no_breaker_6_60_1_6_a() {
    let xray = row(THREE_P_EQUIPMENT, 27712.0, "xray");
    assert_eq!((xray.at, xray.conductor_size), (0.0, -1.0));
    assert!(xray.breaker_warning.unwrap().contains("6.60.1.6(A)"));
}

/// A welder of `i1max` amperes at 400 V three-phase with a field overridden, its row read back.
fn welder_with(i1max: f64, extra: Value) -> LoadRow {
    let mut load = json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 3,
        "load_data": { "load_type": THREE_P_EQUIPMENT, "quantity": 1, "varies": i1max * 400.0 * 1.732,
            "continuous": true, "equipment": "welder" } });
    load.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let nodes = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        load,
    ];
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap().rows["L"].clone()
}

/// 6.30.2.2(A): a welder breaker overridden past 200 % of I1max is an error, not the
/// compliant-rows note; 6.30.2.1(A)/6.30.2.2(B): conductors overridden under I1max and
/// under half the breaker are flagged on the conductor.
#[test]
fn a_welder_checked_against_6_30_2_when_overridden() {
    let breaker = welder_with(40.0, json!({ "overrided_at": 100 }));
    let warning = breaker.breaker_warning.expect("breaker warning");
    assert!(
        warning.contains("may not exceed 200 % of I1max"),
        "{warning}"
    );
    assert!(warning.contains("80 A at most"), "{warning}");
    assert_eq!(breaker.breaker_note, None);

    // 5.5 mm² at 60 °C terminations carries 30 A: under the 40 A I1max the conductors
    // must carry and under half the 80 A breaker.
    let conductors = welder_with(40.0, json!({ "overrided_conductor_size": 5.5 }));
    let warning = conductors.conductor_warning.expect("conductor warning");
    assert!(warning.contains("6.30.2.1(A)"), "{warning}");
    assert!(warning.contains("6.30.2.2(B)"), "{warning}");
}

/// PEC 2017 6.30.2.2 (PDF p. 643, printed 619): where 200 % is not a standard rating, the
/// next higher one is permitted, for the welder ((A), 200 % of I1max) and for its conductors
/// ((B), 200 % of their ampacity). I1max 65 A: 200 % is 130 A, not in Table 2.40.1.6(A),
/// so 150 A stands. 14 mm² at the 75 °C terminations of a circuit over 100 A (1.10.1.14(C))
/// carries 65 A (Table 3.10.2.6(B)(16)): I1max (6.30.2.1(A)), and 130 A again for (B).
#[test]
fn a_welder_breaker_may_take_the_next_standard_rating_over_200_percent_6_30_2_2() {
    let fits = welder_with(
        65.0,
        json!({ "overrided_at": 150, "overrided_conductor_size": 14 }),
    );
    assert_eq!(fits.ampacity, Some(65.0));
    assert_eq!(fits.breaker_warning, None, "{:?}", fits.breaker_warning);
    assert_eq!(fits.conductor_warning, None, "{:?}", fits.conductor_warning);

    // 175 A is past 150 A, the next standard rating over 130 A, on both counts.
    let over = welder_with(
        65.0,
        json!({ "overrided_at": 175, "overrided_conductor_size": 14 }),
    );
    let breaker = over.breaker_warning.expect("breaker warning");
    assert!(breaker.contains("150 A at most"), "{breaker}");
    let conductor = over.conductor_warning.expect("conductor warning");
    assert!(conductor.contains("6.30.2.2(B)"), "{conductor}");
    assert!(!conductor.contains("6.30.2.1(A)"), "{conductor}");
}

/// A rating entered for a fire pump or X-ray circuit clears the "enter its rating"
/// prompt into a note; without one it stays a warning on a breaker of 0 ("-").
#[test]
fn an_entered_fire_pump_or_xray_rating_clears_the_prompt() {
    let entered = |equipment: &str, load_type: &str| {
        let nodes = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
            json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 3, "overrided_at": 200,
                "load_data": { "load_type": load_type, "quantity": 1, "varies": 44,
                    "continuous": true, "equipment": equipment } }),
        ];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["L"].clone()
    };
    let pump = entered("fire_pump", THREE_P_MOTOR_RATED_CURRENT);
    assert_eq!(pump.breaker_warning, None);
    let note = pump.breaker_note.expect("note");
    assert!(
        note.contains("entered") && !note.contains("enter its rating"),
        "{note}"
    );
    let xray = entered("xray", THREE_P_EQUIPMENT);
    assert_eq!(xray.breaker_warning, None);
    let note = xray.breaker_note.expect("note");
    assert!(
        note.contains("entered") && !note.contains("enter its breaker"),
        "{note}"
    );
}

/// Equipment on a general lighting row (a stale value switched over from another load
/// type) sizes nothing: the row is sized as lighting (4000 VA continuous at 230 V is
/// 17.39 A × 125 %, a multioutlet 30 A circuit, not a welder's 35 A).
#[test]
fn equipment_on_general_lighting_sizes_nothing() {
    let lighting = row(GENERAL_LIGHTING, 4000.0, "welder");
    assert_eq!(lighting.at, 30.0);
    assert_eq!(lighting.breaker_note, None);
    assert_eq!(lighting, row(GENERAL_LIGHTING, 4000.0, ""));
}
