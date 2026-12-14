//! A panel main's feeder by PEC 2017 2.15.1.2(A)(1) and 2.15.1.3 (noncontinuous load plus
//! 125 % of the continuous) and, with motors, 4.30.2.4 for its conductor and 4.30.5.2(A) /
//! 4.30.5.3 for its breaker, worked against App. D Ex. D10 (p. 1053).

use heda_core::session::Session;
use serde_json::{json, Value};

/// A supply that is not a service, so 2.30.6.10's minimum stays out of the way.
fn root(phase: &str) -> Value {
    json!({ "id": "root", "node_type": "root",
        "highest_unit_form": { "phase": phase, "is_service": false } })
}

fn panel(phase: &str) -> Value {
    json!({
        "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": if phase == "one_phase" { 2 } else { 3 },
        "panel_data": { "name": "P", "phase": phase, "ambient_temperature": 30 }
    })
}

fn load(id: &str, circuit: f64, load_type: &str, varies: f64, continuous: bool) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": "P", "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": load_type, "quantity": 1, "varies": varies,
            "continuous": continuous }
    })
}

fn rows(nodes: Vec<Value>) -> (f64, f64) {
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    (all.rows["P"].at, all.rows["P"].conductor_size)
}

#[test]
fn d10_three_motors_take_125_percent_of_the_largest_and_a_125_a_breaker() {
    // 25, 20 and 10 hp at 34, 27 and 14 A (Table 4.30.14.4). Conductor: 34 + 27 + 14 +
    // 34 × 0.25 = 83.5 A → 22 mm² (85 A at 75 °C, the column of a circuit over 100 A).
    // Breaker: the 25 hp motor's 90 A inverse time breaker (250 % of 34 A, next rating)
    // + 27 + 14 = 131 A, "Use 125 Amperes ITD".
    let motor = |id, circuit, flc| load(id, circuit, "three_phase_motor_rated_current", flc, true);
    let nodes = vec![
        root("three_phase_delta"),
        panel("three_phase_delta"),
        motor("m25", 1.0, 34.0),
        motor("m20", 2.0, 27.0),
        motor("m10", 3.0, 14.0),
    ];
    // Read back from the session: feeder load 83.5 A; the 125 A breaker is the largest
    // standard rating not over the 131 A ceiling (90 + 27 + 14).
    let mut session = Session::default();
    let all = session.open(json!({}), nodes.clone()).unwrap();
    assert!((all.rows["P"].feeder_load.unwrap() - 83.5).abs() < 1e-9);
    assert_eq!(
        (all.rows["P"].at, all.rows["P"].conductor_size),
        (125.0, 22.0)
    );
    assert_eq!(rows(nodes), (125.0, 22.0));
}

#[test]
fn the_ceiling_takes_the_largest_branch_breaker_even_on_a_smaller_motor() {
    // D10's motors, with the 10 hp motor's breaker overridden to 100 A, now the largest
    // device (4.30.5.2(A)). Load still 83.5 A (125 % of the 34 A motor, 4.30.2.4(1)).
    // Ceiling: 100 + 34 + 27 = 161 A → 150 A. Taking the 34 A motor's 90 A instead would
    // give 131 A → 125 A.
    let motor = |id, circuit, flc| load(id, circuit, "three_phase_motor_rated_current", flc, true);
    let mut m10 = motor("m10", 3.0, 14.0);
    m10["overrided_at"] = json!(100);
    let nodes = vec![
        root("three_phase_delta"),
        panel("three_phase_delta"),
        motor("m25", 1.0, 34.0),
        motor("m20", 2.0, 27.0),
        m10,
    ];
    assert_eq!(rows(nodes), (150.0, 22.0));
}

#[test]
fn a_feeder_adds_25_percent_to_its_continuous_load_only() {
    // 2.15.1.3: 3680 VA of continuous lighting (16 A × 1.25 = 20 A) and 2300 VA of
    // noncontinuous outlets (10 A) need 30 A, on 5.5 mm² (30 A at 60 °C). At 125 % of all
    // 26 A it would be 32.5 A and a 35 A breaker.
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        load("l", 1.0, "lighting_load", 3680.0, true),
        load("o", 2.0, "convenience_outlet", 2300.0, false),
    ];
    assert_eq!(rows(nodes), (30.0, 5.5));
}

#[test]
fn a_feeder_needs_no_30_a_floor() {
    // 400 VA of continuous lighting is 1.74 A × 1.25: the smallest rating, 15 A, on 2.0 mm².
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        load("l", 1.0, "lighting_load", 400.0, true),
    ];
    assert_eq!(rows(nodes), (15.0, 2.0));
}

#[test]
fn a_motor_and_other_loads_follow_4_30_2_4_and_4_30_5_3() {
    // 3 hp single-phase motor, 17 A (Table 4.30.14.2), on a 45 A breaker (250 % = 42.5 A).
    // Lighting 2300 VA continuous (10 A × 1.25 = 12.5 A), outlets 1840 VA noncontinuous (8 A).
    // Conductor: 12.5 + 8 + 17 × 1.25 = 41.75 A → 14 mm² (8.0 mm² is 40 A at 60 °C).
    // Breaker: 12.5 + 8 + 45 = 65.5 A, at most → 60 A.
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        load("m", 1.0, "one_phase_motor_rated_current", 17.0, true),
        load("l", 2.0, "lighting_load", 2300.0, true),
        load("o", 3.0, "convenience_outlet", 1840.0, false),
    ];
    assert_eq!(rows(nodes), (60.0, 14.0));
}

/// A 400Y/230 V main "P" feeding a three-phase sub-panel "S" (4 wires each).
fn wye_main_and_sub(circuit: Value) -> Vec<Value> {
    let mut sub = panel("three_phase_wye");
    sub["id"] = json!("S");
    sub["parent_id"] = json!("P");
    sub["panel_data"]["name"] = json!("S");
    let mut main = panel("three_phase_wye");
    main["conductor_qty"] = json!(4);
    sub["conductor_qty"] = json!(4);
    let mut circuit = circuit;
    circuit["parent_id"] = json!("S");
    circuit["phase_assignment"] = json!("A");
    vec![root("three_phase_wye"), main, sub, circuit]
}

#[test]
fn a_sub_panel_brings_its_unbalanced_phases_to_its_feeder() {
    // 4600 VA of noncontinuous lighting on phase A of the sub-panel is 20 A on phase A of
    // the main too (4600 ÷ 230 V), not 4600 VA spread over three phases (6.67 A). The
    // main is sized on its most loaded phase, so its breaker is 20 A.
    let mut session = Session::default();
    let all = session
        .open(
            json!({}),
            wye_main_and_sub(load("l", 1.0, "lighting_load", 4600.0, false)),
        )
        .unwrap();
    assert_eq!(all.rows["P"].current, 20.0);
    assert_eq!(all.rows["P"].at, 20.0);
}

#[test]
fn a_motor_in_a_sub_panel_loads_its_own_phase_of_the_main() {
    // A 20 A single-phase motor on phase A of the sub-panel. Main load (4.30.2.4(1)):
    // 20 A × 1.25 = 25 A on phase A. Ceiling (4.30.5.2(A)): its 50 A breaker (250 % of
    // 20 A) on phase A → 50 A. Conductor: 25 A at the 60 °C column (≤ 100 A): 3.5 mm² is
    // 20 A, 5.5 mm² is 30 A. The same as with the motor directly on the main.
    let motor = load("m", 1.0, "one_phase_motor_rated_current", 20.0, true);
    let mut session = Session::default();
    let all = session.open(json!({}), wye_main_and_sub(motor)).unwrap();
    assert_eq!(
        (all.rows["P"].at, all.rows["P"].conductor_size),
        (50.0, 5.5)
    );
}

#[test]
fn balancing_weighs_a_sub_panels_own_phases() {
    // S puts its 4600 VA all on phase A of P, so P's two 1000 VA lighting circuits
    // (on A by circuit number) belong on B and C, not spread as if S were balanced.
    let mut nodes = wye_main_and_sub(load("l", 1.0, "lighting_load", 4600.0, false));
    for (id, circuit) in [("x", 3.0), ("y", 4.0)] {
        let mut lighting = load(id, circuit, "lighting_load", 1000.0, false);
        lighting["phase_assignment"] = json!("A");
        nodes.push(lighting);
    }
    let mut session = Session::default();
    let opened = session.open(json!({}), nodes).unwrap();
    assert_eq!(
        opened.rows["S"].phase_loads,
        Some([Some(4600.0), Some(0.0), Some(0.0)])
    );
    let answer =
        heda_core::dispatch::dispatch(&mut session, "balance_panel", json!({ "panel_id": "P" }))
            .unwrap();
    assert_eq!(answer, json!([["x", "B"], ["y", "C"]]));
}

/// A motor row of quantity n is n motors on one branch circuit (PEC 2017 4.30.4.3), not
/// one motor of n times the full-load current. Two 18 A motors:
/// - conductor, 4.30.2.4: 1.25 × 18 + 18 = 40.5 A, not 1.25 × 36 = 45 A;
/// - breaker, 4.30.4.3(C)(4): at most the largest motor's Table 4.30.4.2 rating (250 % of
///   18 A = 45 A, a standard rating) + the other's 18 A = 63 A → 60 A, not 250 % × 36 = 90 A;
/// - feeder, 4.30.2.4: 36 + 0.25 × 18 = 40.5 A; 4.30.5.2(A) ceiling: the 60 A branch
///   device in place of its motors' 36 A → 60 A, the largest rating within it.
#[test]
fn a_row_of_two_motors_is_two_motors_on_one_branch_circuit() {
    let mut two = load("m", 1.0, "three_phase_motor_rated_current", 18.0, true);
    two["load_data"]["quantity"] = json!(2);
    two["conductor_qty"] = json!(3);
    let nodes = vec![root("three_phase_wye"), panel("three_phase_wye"), two];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    let m = &all.rows["m"];
    assert_eq!((m.current, m.at), (36.0, 60.0));
    // 40.5 A at the 60 °C terminations of a 60 A circuit: 8.0 mm² is 40 A, 14 mm² 55 A.
    assert_eq!(m.conductor_size, 14.0);
    assert_eq!(m.breaker_warning, None);
    assert_eq!(all.rows["P"].at, 60.0);
}

/// 4.30.2.4(1) (PDF 368, printed 345): the 25 % is on each line's own largest motor, not
/// once on one line chosen by circuit number. Line A holds a 50 A motor; line B a 50 A
/// motor and three 28 A motors. Line B: 1.25 × 50 + 3 × 28 = 146.5 A → 60 mm² (155 A at
/// 75 °C; 50 mm² is 140 A). Adding the 25 % once gives line B 134 A when the A motor has
/// the lower circuit number, whichever order the rows are stored in. Ceiling
/// (4.30.5.2(A)): line B's loads, 134 A, with its 50 A motor's 125 A breaker in place of
/// its 50 A full-load current, 209 A; the largest standard rating within it is 200 A.
#[test]
fn each_line_takes_125_percent_of_its_largest_motor() {
    let design = |a_circuit: f64| {
        let motor = |id: &str, circuit: f64, flc: f64, phase: &str, quantity: f64| {
            let mut m = load(id, circuit, "one_phase_motor_rated_current", flc, false);
            m["phase_assignment"] = json!(phase);
            m["load_data"]["quantity"] = json!(quantity);
            m
        };
        let nodes = vec![
            root("three_phase_wye"),
            panel("three_phase_wye"),
            motor("m1", a_circuit, 50.0, "A", 1.0),
            motor("m2", 5.0 - a_circuit, 50.0, "B", 1.0),
            motor("m3", 6.0, 28.0, "B", 3.0),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        (
            all.rows["P"].feeder_load.unwrap(),
            all.rows["P"].at,
            all.rows["P"].conductor_size,
        )
    };
    assert_eq!(design(1.0), design(4.0));
    assert!((design(1.0).0 - 146.5).abs() < 1e-9);
    assert_eq!((design(1.0).1, design(1.0).2), (200.0, 60.0));
}

/// PEC 2017 2.20.3.11 (PDF 79, printed 56) and 4.30.2.4(1)-(2) (PDF 368, printed 345):
/// 125 % of "the highest rated motor" plus the sum of "all the other motors". Two 20 A
/// single-phase motors tied for the largest add the 25 % once: 1.25 × 20 + 20 = 45 A, not
/// 1.25 × 20 × 2 = 50 A. Breaker: one motor's 50 A (250 % of 20 A) + the other's 20 A = 70 A
/// (4.30.5.2(A)), a standard rating.
#[test]
fn two_motors_tied_for_the_largest_add_25_percent_once() {
    let motor = |id, circuit| load(id, circuit, "one_phase_motor_rated_current", 20.0, true);
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        motor("a", 1.0),
        motor("b", 2.0),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    let p = &all.rows["P"];
    assert!((p.feeder_load.unwrap() - 45.0).abs() < 1e-9);
    assert_eq!(p.at, 70.0);
}

/// 4.30.4.3(C)(4) applies to an overridden breaker as well: 4.30.4.2(C)(1) Exception No.
/// 2(c) for the largest motor (400 % of 18 A = 72 A) + the other's 18 A = 90 A.
#[test]
fn an_overridden_breaker_on_several_motors_is_capped_on_the_largest() {
    let row = |at: f64| {
        let mut two = load("m", 1.0, "three_phase_motor_rated_current", 18.0, true);
        two["load_data"]["quantity"] = json!(2);
        two["overrided_at"] = json!(at);
        let nodes = vec![root("three_phase_wye"), panel("three_phase_wye"), two];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["m"].clone()
    };
    assert_eq!(row(90.0).breaker_warning, None);
    assert!(row(100.0)
        .breaker_warning
        .is_some_and(|w| w.contains("90 A")));
}

/// 4.30.5.2(A), 4.30.5.3 (PDF 381, printed 358): a feeder of one motor may take its branch
/// breaker. A 34 A motor's is 90 A (250 %, 85 A → 90 A) and a 22 A one's 60 A (55 A →
/// 60 A); the delta and single-phase phase totals give the ceiling as 89.999…, which must
/// still take 90 A, not one rating less.
#[test]
fn a_feeder_of_one_motor_takes_its_branch_breaker_on_every_supply() {
    let one = |phase: &str, load_type: &str, flc: f64| {
        let nodes = vec![
            root(phase),
            panel(phase),
            load("m", 1.0, load_type, flc, true),
        ];
        rows(nodes).0
    };
    assert_eq!(
        one("three_phase_delta", "three_phase_motor_rated_current", 34.0),
        90.0
    );
    assert_eq!(
        one("three_phase_delta", "three_phase_motor_rated_current", 22.0),
        60.0
    );
    assert_eq!(
        one("one_phase", "one_phase_motor_rated_current", 22.0),
        60.0
    );
    assert_eq!(
        one("three_phase_wye", "three_phase_motor_rated_current", 34.0),
        90.0
    );
}

/// 4.30.5.2(A) (PDF 381, printed 358) caps the main of a motor feeder, an override too:
/// a 12 A motor's 30 A branch breaker plus 4000 VA of continuous lighting (21.74 A)
/// leaves a 51.74 A ceiling, so a 1600 A main over it is a warning, 40 A is not.
#[test]
fn an_overridden_main_is_checked_against_the_motor_feeder_ceiling() {
    let warning = |at: f64| {
        let mut p = panel("one_phase");
        p["overrided_at"] = json!(at);
        let nodes = vec![
            root("one_phase"),
            p,
            load("m", 1.0, "one_phase_motor_rated_current", 12.0, false),
            load("l", 2.0, "lighting_load", 4000.0, true),
        ];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["P"]
            .breaker_warning
            .clone()
    };
    assert_eq!(warning(40.0), None);
    assert!(warning(1600.0).is_some_and(|w| w.contains("4.30.5.2(A)")));
}

/// PEC 2017 2.30.7.1(A) (PDF p. 103): a service breaker is rated no higher than its
/// conductors' ampacity; Ex. No. 1 permits the motor ratings of 4.30.5.2 (the ceiling),
/// Ex. No. 2 the next rating up of 2.40.1.4(B), (C). A feeder has the same from
/// 4.30.5.2(A), (B): an overridden main past the ceiling stands only on conductors it
/// protects, service or not. A 12 A motor's 30 A ceiling: 1600 A on conductors sized for
/// its 15 A warns; 100 A on 100 mm² does not.
#[test]
fn an_overridden_main_past_the_motor_ceiling_stands_only_on_conductors_it_protects() {
    let warning = |is_service: Option<bool>, at: f64, conductor: Option<f64>| {
        let mut p = panel("one_phase");
        p["overrided_at"] = json!(at);
        if let Some(size) = conductor {
            p["overrided_conductor_size"] = json!(size);
        }
        let supply = json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "one_phase", "is_service": is_service } });
        let nodes = vec![
            supply,
            p,
            load("m", 1.0, "one_phase_motor_rated_current", 12.0, false),
        ];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["P"]
            .breaker_warning
            .clone()
    };
    for service in [None, Some(true), Some(false)] {
        let past = warning(service, 1600.0, None);
        assert!(past.is_some_and(|w| w.contains("4.30.5.2(A)") && w.contains("2.40.1.4")));
        assert_eq!(warning(service, 100.0, Some(100.0)), None);
    }
}

/// 2.15.1.2(A)(1), 4.30.2.4: an overridden main conductor still carries the feeder load.
/// The same 12 A motor and 4000 VA of continuous lighting are 36.74 A; a 2.0 mm²
/// conductor (15 A) does not, 8 mm² (40 A) does.
#[test]
fn an_overridden_main_conductor_must_still_carry_the_feeder_load() {
    let warning = |size: f64| {
        let mut p = panel("one_phase");
        p["overrided_conductor_size"] = json!(size);
        let nodes = vec![
            root("one_phase"),
            p,
            load("m", 1.0, "one_phase_motor_rated_current", 12.0, false),
            load("l", 2.0, "lighting_load", 4000.0, true),
        ];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["P"]
            .conductor_warning
            .clone()
    };
    assert_eq!(warning(8.0), None);
    assert!(warning(2.0).is_some_and(|w| w.contains("feeder load")));
}

/// PEC 2017 2.40.7.8 (PDF p. 116, printed 93): where the highest continuous trip
/// setting of a breaker is 1200 A or higher, documentation and a clearing-time
/// reduction method shall be provided. The row warns at AT or AF of 1200 A, not 1000 A.
#[test]
fn a_main_of_1200_a_or_more_is_flagged_for_arc_energy_reduction_2_40_7_8() {
    let warning = |at: f64, af: f64| {
        let mut p = panel("one_phase");
        if at > 0.0 {
            p["overrided_at"] = json!(at);
        }
        if af > 0.0 {
            p["overrided_ampere_frames"] = json!(af);
        }
        let nodes = vec![
            root("one_phase"),
            p,
            load("l", 1.0, "lighting_load", 4000.0, true),
        ];
        let mut session = Session::default();
        session.open(json!({}), nodes).unwrap().rows["P"].clone()
    };
    assert_eq!(warning(1000.0, 0.0).breaker_note, None);
    assert!(warning(1200.0, 0.0)
        .breaker_note
        .is_some_and(|w| w.contains("2.40.7.8")));
    assert!(warning(0.0, 1200.0)
        .breaker_note
        .is_some_and(|w| w.contains("2.40.7.8")));
}

/// 4.30.5.2(A)'s ceiling with 2.15.1.3's "not less than": a 6 A motor (15 A branch
/// breaker) beside 184 000 VA continuous lighting (1000 A of feeder load) loads
/// 1007.5 A against a 1015 A ceiling, between the 1000 A and 1200 A ratings, so the
/// main takes 1200 A, over the ceiling, and the row says so.
#[test]
fn a_motor_feeder_breaker_past_its_ceiling_says_so() {
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        load("m", 1.0, "one_phase_motor_rated_current", 6.0, false),
        load("l", 2.0, "lighting_load", 184_000.0, true),
    ];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["P"].clone();
    assert_eq!(row.at, 1200.0);
    // A computed main no rating fits under is a note, not an error: its AT draws no red.
    assert_eq!(row.breaker_warning, None);
    let note = row.breaker_note.expect("breaker note");
    assert!(note.contains("1015 A ceiling"), "{note}");
    assert!(note.contains("1200 A main"), "{note}");
}

/// That 1200 A main stands only under 4.30.5.2(B), on the conductors' ampacity: over
/// 800 A they carry it (2.40.1.4(C)), not the 1007.5 A load alone.
#[test]
fn a_motor_feeder_main_past_its_ceiling_has_conductors_that_carry_it() {
    let mut three_sets = panel("one_phase");
    three_sets["conductor_sets"] = json!(3);
    let nodes = vec![
        root("one_phase"),
        three_sets,
        load("m", 1.0, "one_phase_motor_rated_current", 6.0, false),
        load("l", 2.0, "lighting_load", 184_000.0, true),
    ];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["P"].clone();
    assert_eq!(row.at, 1200.0);
    assert!(
        row.ampacity.is_some_and(|a| a >= 1200.0),
        "{:?}",
        row.ampacity
    );
    assert_eq!(row.conductor_warning, None);
}

/// Opening a file whose tree the edit rules refuse (a 3P-Y panel under a delta
/// supply, no transformer modeled between them) still shows why on the panel's row:
/// the supply check is not edit-time only.
#[test]
fn a_panel_on_the_wrong_supply_says_so_on_its_row() {
    let nodes = vec![
        root("three_phase_delta"),
        panel("three_phase_wye"),
        load("l", 1.0, "lighting_load", 2300.0, false),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    let warning = all.rows["P"].clone().load_warning.expect("supply warning");
    assert!(warning.contains("3P-Y panel needs"), "{warning}");

    let nodes = vec![
        root("three_phase_wye"),
        panel("three_phase_wye"),
        load("l", 1.0, "lighting_load", 2300.0, false),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert_eq!(all.rows["P"].load_warning, None);
}

/// A panel's displayed current is the rounded sum of its rows' exact currents, not
/// the sum of the rounded rows: two loads of 34.624 A each (shown 34.62 A) total
/// 69.248 A, shown 69.25 A, not the 69.24 A their rounded rows add to.
#[test]
fn a_panel_current_is_the_rounded_sum_of_exact_row_currents() {
    let nodes = vec![
        root("one_phase"),
        panel("one_phase"),
        load("a", 1.0, "lighting_load", 7963.52, false),
        load("b", 2.0, "lighting_load", 7963.52, false),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert_eq!(all.rows["a"].current, 34.62);
    assert_eq!(all.rows["P"].current, 69.25);
}

/// 4.30.2.4(1) and 4.30.5.2(A) line by line, through a sub-panel: S holds a 20 A motor
/// on A and one on B (25 % each, 25 A a phase at S). P adds 30 A of lighting on B, so
/// B there is 30 + 25 = 55 A and the ceiling on B is 30 + 50 (the B motor's breaker) =
/// 80 A: an 80 A main (the largest rating within the ceiling, as the feeder is not
/// motors only). Passing up only S's single largest motor (on A) would leave B at
/// 50 A with a 50 A ceiling and a 50 A main, under the sub-feeder on B.
#[test]
fn a_sub_panels_motors_on_other_lines_add_their_25_percent_above_it() {
    let mut sub = panel("three_phase_wye");
    sub["id"] = json!("S");
    sub["parent_id"] = json!("P");
    sub["panel_data"]["name"] = json!("S");
    let mut main = panel("three_phase_wye");
    main["conductor_qty"] = json!(4);
    sub["conductor_qty"] = json!(4);
    let motor = |id: &str, circuit: f64, phase: &str| {
        let mut m = load(id, circuit, "one_phase_motor_rated_current", 20.0, false);
        m["parent_id"] = json!("S");
        m["phase_assignment"] = json!(phase);
        m
    };
    let mut lighting = load("x", 5.0, "lighting_load", 6900.0, false);
    lighting["phase_assignment"] = json!("B");
    let nodes = vec![
        root("three_phase_wye"),
        main,
        sub,
        motor("ma", 1.0, "A"),
        motor("mb", 2.0, "B"),
        lighting,
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert!((all.rows["P"].feeder_load.unwrap() - 55.0).abs() < 1e-9);
    assert_eq!(all.rows["P"].at, 80.0);
}

/// No finding on a main hides another: a fire pump below, an overridden main past the
/// motor ceiling and 1200 A all say their piece at once, the first and last as notes.
#[test]
fn a_main_says_everything_that_applies_to_it() {
    let mut p = panel("one_phase");
    p["overrided_at"] = json!(1600);
    let mut pump = load("F", 1.0, "one_phase_motor_rated_current", 44.0, false);
    pump["load_data"]["equipment"] = json!("fire_pump");
    let nodes = vec![root("one_phase"), p, pump];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["P"].clone();
    let warning = row.breaker_warning.expect("ceiling warning");
    assert!(warning.contains("4.30.5.2(A)"), "{warning}");
    let note = row.breaker_note.expect("notes");
    assert!(note.contains("6.95.1.4(B)(2)(a)(1)"), "{note}");
    assert!(note.contains("2.40.7.8"), "{note}");
}

/// 2.40.7.8 on a load's own breaker too, not only a panel main: a 1600 A lighting
/// branch breaker is flagged for arc-energy reduction.
#[test]
fn a_load_breaker_of_1200_a_or_more_is_flagged_too() {
    let mut l = load("l", 1.0, "lighting_load", 4000.0, true);
    l["overrided_at"] = json!(1600);
    let nodes = vec![root("one_phase"), panel("one_phase"), l];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["l"].clone();
    assert!(row.breaker_note.is_some_and(|n| n.contains("2.40.7.8")));
}

/// A 0 A motor (only from an opened file or a field patch) does not turn the ceiling
/// into NaN: beside a 20 A motor (50 A breaker) the ceiling past a 60 A overridden
/// main is that motor's 50 A.
#[test]
fn a_zero_a_motor_does_not_drop_the_ceiling_line() {
    let mut p = panel("one_phase");
    p["overrided_at"] = json!(60);
    let mut zero = load("z", 1.0, "one_phase_motor_rated_current", 0.0, false);
    zero["overrided_at"] = json!(100);
    let nodes = vec![
        root("one_phase"),
        p,
        zero,
        load("m", 2.0, "one_phase_motor_rated_current", 20.0, false),
    ];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["P"].clone();
    assert!(row.feeder_load.is_some_and(|v| v.is_finite()));
    let warning = row.breaker_warning.expect("ceiling warning");
    assert!(warning.contains("50 A ceiling"), "{warning}");
}

/// A main breaker past every conductor's ampacity refuses on the breaker, not the
/// load: 4000 VA continuous (21.74 A) under a 1600 A override has no conductor that
/// 2.40.1.4 protects at 1600 A, and the warning must say so, not that no conductor
/// "carries 21.74 A".
#[test]
fn a_feeder_breaker_past_every_conductor_names_the_breaker_not_the_load() {
    let mut p = panel("one_phase");
    p["overrided_at"] = json!(1600);
    let nodes = vec![
        root("one_phase"),
        p,
        load("l", 1.0, "lighting_load", 4000.0, true),
    ];
    let mut session = Session::default();
    let row = session.open(json!({}), nodes).unwrap().rows["P"].clone();
    let warning = row.conductor_warning.expect("warning");
    assert!(warning.contains("1600 A breaker"), "{warning}");
    assert!(!warning.contains("carries 21.74"), "{warning}");
}
