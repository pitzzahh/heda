//! Voltage drop on single-phase and 400Y/230 V systems, by PEC 2017 App. D Ex. D15's
//! VD = k·I·Z (PDF p. 1083, printed 1057), k = 2 single-phase and 1.732 three-phase, with
//! Z the effective Z at 0.85 PF of Ch. 10 Table 10.1.1.9 (PDF p. 967, printed 942), PVC
//! conduit: 3.5 mm² 1.7, 5.5 mm² 1.1, 14 mm² 0.44, 22 mm² 0.29, 80 mm² 0.088 Ω per 305 m.
//! Each value is worked by hand in its comment.

use heda_core::model::{load_types, phases};
use heda_core::session::Session;
use heda_core::voltage_drop::VoltageDropRow;
use serde_json::{json, Value};

fn merge(mut base: Value, extra: Value) -> Value {
    let fields = base.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    base
}

fn root(phase: &str) -> Value {
    json!({ "id": "root", "node_type": "root",
        "highest_unit_form": { "distribution_unit": "Transformer", "phase": phase } })
}

fn run(size: f64, length: f64) -> Value {
    json!({ "conductor_sets": 1, "conductor_qty": 3, "conduit_type": "PVC",
        "overrided_conductor_size": size, "length": length })
}

fn panel(phase: &str, extra: Value) -> Value {
    merge(
        json!({ "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "panel_data": { "name": "P", "phase": phase, "ambient_temperature": 30 } }),
        extra,
    )
}

fn load(id: &str, circuit: f64, load_type: &str, va: f64, extra: Value) -> Value {
    merge(
        json!({ "id": id, "node_type": "load", "parent_id": "P", "circuit_number": circuit,
            "load_data": { "load_type": load_type, "quantity": 1, "varies": va,
                "load_description": id, "continuous": false } }),
        extra,
    )
}

fn drops(nodes: Vec<Value>) -> Vec<VoltageDropRow> {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap();
    session.voltage_drops()
}

fn row<'a>(drops: &'a [VoltageDropRow], id: &str) -> &'a VoltageDropRow {
    drops.iter().find(|d| d.id == id).unwrap()
}

#[test]
fn single_phase_runs_take_k_2() {
    // 2300 VA lighting at 230 V: 10 A on the feeder and the branch.
    // Feeder, 14 mm², 20 m: 2 × 10 × 0.44 × 20 / 305 = 0.57705 V → 0.577.
    // Branch, 3.5 mm², 15 m: 2 × 10 × 1.7 × 15 / 305 = 1.67213 V → 1.6721.
    // Total (0.577 + 1.6721) / 230 = 0.97787 % → 0.9779 %.
    let drops = drops(vec![
        root(phases::ONE_PHASE),
        panel(phases::ONE_PHASE, run(14.0, 20.0)),
        load("L", 1.0, load_types::LIGHTING_LOAD, 2300.0, run(3.5, 15.0)),
    ]);
    let (p, l) = (row(&drops, "P"), row(&drops, "L"));
    assert_eq!(p.voltage_per_segment, Some(0.577));
    assert_eq!(l.voltage_per_segment, Some(1.6721));
    assert_eq!(l.voltage_at_end_circuit, Some(2.2491));
    assert_eq!(l.percent_voltage_drop, Some(0.9779));
}

/// The AT-as-current switch on a circuit with no breaker (a fire pump's, AT 0) falls
/// back to the load current: 44 A over 3.5 mm², 15 m is 2 × 44 × 1.7 × 15 / 305 =
/// 7.3574 V, never a 0 A / 0 V drop.
#[test]
fn the_at_as_current_switch_without_a_breaker_keeps_the_load_current() {
    let drops = drops(vec![
        root(phases::ONE_PHASE),
        panel(phases::ONE_PHASE, run(14.0, 20.0)),
        merge(
            load(
                "F",
                1.0,
                load_types::ONE_P_MOTOR_RATED_CURRENT,
                44.0,
                merge(
                    run(3.5, 15.0),
                    json!({ "is_at_used_as_currents_value": true }),
                ),
            ),
            json!({
                "load_data": { "load_type": load_types::ONE_P_MOTOR_RATED_CURRENT,
                    "quantity": 1, "varies": 44, "load_description": "F",
                    "continuous": false, "equipment": "fire_pump" }
            }),
        ),
    ]);
    let f = row(&drops, "F");
    assert_eq!(f.current, 44.0);
    assert_eq!(f.voltage_per_segment, Some(7.3574));
}

#[test]
fn a_400y_230_v_feeder_takes_1_732_on_400_v_and_its_one_phase_branch_k_2_on_230_v() {
    // Wye panel, 22 mm², 50 m: a 20 784 VA three-phase load (20 784 / (400 × 1.732) =
    // 30 A) and a 2300 VA lighting load on phase A (10 A). Phase currents: A
    // (20 784/3 + 2300)/230 = 40.12 A, B and C 30.12 A; the neutral carries their
    // difference, 10 A on A. Worst phase A's drop with its neutral return is
    // (40.12 + 10) × 0.29 × 50/305 = 2.3829 V on 230 V (1.0360 %), above the balanced
    // 1.732 × 33.32 × 0.29 × 50/305 = 2.744 V on 400 V (0.686 %), so the feeder
    // segment is 1.0360 % of 400 V = 4.1441 V.
    // Three-phase branch, 5.5 mm², 30 m: 1.732 × 30 × 1.1 × 30 / 305 = 5.6219 V;
    // total (4.1441 + 5.6219) / 400 = 2.4415 %.
    // One-phase branch, 3.5 mm², 15 m, on 230 V: 2 × 10 × 1.7 × 15 / 305 = 1.6721 V after
    // the feeder's 4.1441 / 400 × 230 = 2.3829 V: 4.055 / 230 = 1.7630 %.
    let drops = drops(vec![
        root(phases::THREE_PHASE_WYE),
        panel(phases::THREE_PHASE_WYE, run(22.0, 50.0)),
        load(
            "M",
            1.0,
            load_types::THREE_P_EQUIPMENT,
            20_784.0,
            run(5.5, 30.0),
        ),
        load("L", 2.0, load_types::LIGHTING_LOAD, 2300.0, run(3.5, 15.0)),
    ]);
    let (p, m, l) = (row(&drops, "P"), row(&drops, "M"), row(&drops, "L"));
    assert_eq!((p.current, p.voltage_per_segment), (40.12, Some(4.1441)));
    assert_eq!(m.voltage_per_segment, Some(5.6219));
    assert_eq!(m.percent_voltage_drop, Some(2.4415));
    assert_eq!(l.voltage_per_segment, Some(1.6721));
    assert_eq!(l.voltage_at_end_circuit, Some(4.055));
    assert_eq!(l.percent_voltage_drop, Some(1.763));
}

/// A wye feeder loaded on one phase only drops on that phase and back on the neutral:
/// 460.48 A on phase A over two sets of 175 mm² (0.053 Ω/305 m PVC) for 18 m is
/// 2 × 460.48 × 0.053 × 18 / 305 / 2 = 1.4402 V line-to-neutral, 0.6262 % of 230 V.
/// The balanced √3 drop on the same run is 0.31 %, so the feeder takes the higher.
#[test]
fn a_wye_feeder_takes_the_worst_phase_drop_with_its_neutral_return() {
    let drops = drops(vec![
        root(phases::THREE_PHASE_WYE),
        panel(
            phases::THREE_PHASE_WYE,
            merge(run(175.0, 18.0), json!({ "conductor_sets": 2 })),
        ),
        load(
            "L",
            1.0,
            load_types::LIGHTING_LOAD,
            460.48 * 230.0,
            run(14.0, 10.0),
        ),
    ]);
    let p = row(&drops, "P");
    assert_eq!(p.percent_voltage_drop, Some(0.6262));
    assert_eq!(p.voltage_per_segment, Some(2.5049));
}

#[test]
fn two_parallel_sets_halve_the_run_z() {
    // 3.10.2.1(H): two sets of 80 mm², 100 m, each carry half. A 138 560 VA three-phase
    // load: 138 560 / 3 / 230 = 200.81 A on the feeder.
    // actual Z = 100 × 0.088 / 305 / 2 = 0.014426 Ω → 0.0144.
    // Balanced VD = 1.732 × 200.81 × 0.014426 = 5.0175 V on 400 V (1.2544 %); a phase's
    // own drop is 200.81 × 0.014426 = 2.897 V on 230 V (1.2595 %), the higher fraction
    // (400/√3 is 230.9 V, not 230 V), so the segment reads 5.0382 V.
    let drops = drops(vec![
        root(phases::THREE_PHASE_WYE),
        panel(
            phases::THREE_PHASE_WYE,
            merge(run(80.0, 100.0), json!({ "conductor_sets": 2 })),
        ),
        load(
            "M",
            1.0,
            load_types::THREE_P_EQUIPMENT,
            138_560.0,
            run(80.0, 10.0),
        ),
    ]);
    let p = row(&drops, "P");
    assert_eq!(p.actual_z, Some(0.0144));
    assert_eq!(p.voltage_per_segment, Some(5.0382));
}

#[test]
fn actual_z_is_the_runs_ohms() {
    // Z × length / 305: 14 mm², 20 m: 0.44 × 20 / 305 = 0.028852 Ω → 0.0289; 3.5 mm²,
    // 15 m: 1.7 × 15 / 305 = 0.083607 Ω → 0.0836. No length, no ohms.
    let drops = drops(vec![
        root(phases::ONE_PHASE),
        panel(phases::ONE_PHASE, run(14.0, 20.0)),
        load("L", 1.0, load_types::LIGHTING_LOAD, 2300.0, run(3.5, 15.0)),
        load(
            "N",
            2.0,
            load_types::LIGHTING_LOAD,
            2300.0,
            json!({ "overrided_conductor_size": 3.5 }),
        ),
    ]);
    assert_eq!(row(&drops, "P").actual_z, Some(0.0289));
    assert_eq!(row(&drops, "L").actual_z, Some(0.0836));
    assert_eq!(row(&drops, "N").actual_z, None);
}

#[test]
fn an_unlisted_size_leaves_the_total_unknown_until_z_is_given() {
    // 600 mm² is not a size of Table 10.1.1.9 (it stops at 500 mm²): no Z, no drop, and
    // the total is unknown, never the feeder's drop shown as the whole.
    let drops_of = |extra: Value| {
        drops(vec![
            root(phases::ONE_PHASE),
            panel(phases::ONE_PHASE, run(14.0, 20.0)),
            load(
                "L",
                1.0,
                load_types::LIGHTING_LOAD,
                2300.0,
                merge(run(600.0, 15.0), extra),
            ),
        ])
    };
    let drops = drops_of(json!({}));
    let l = row(&drops, "L");
    assert_eq!(l.z, None);
    assert_eq!(l.voltage_per_segment, None);
    assert_eq!(l.voltage_at_end_circuit, None);
    assert_eq!(l.percent_voltage_drop, None);
    assert_eq!(l.notes, ["Total drop unknown: L has no listed size"]);
    // The engineer's Z, 0.05 Ω per 305 m: 2 × 10 × 0.05 × 15 / 305 = 0.04918 V → 0.0492;
    // end 0.577 + 0.0492 = 0.6262 V, 0.6262 / 230 = 0.27226 % → 0.2723 %.
    let drops = drops_of(json!({ "overrided_z": 0.05 }));
    let l = row(&drops, "L");
    assert_eq!(l.z, Some(0.05));
    assert_eq!(l.voltage_per_segment, Some(0.0492));
    assert_eq!(l.voltage_at_end_circuit, Some(0.6262));
    assert_eq!(l.percent_voltage_drop, Some(0.2723));
    assert!(l.notes.is_empty());
}

#[test]
fn a_zero_length_run_is_unknown_and_says_its_length_is_not_set() {
    // A 0 m run is no run (decision D3): its drop and every total below it stay unknown,
    // and the note names the missing length, not a size.
    let drops = drops(vec![
        root(phases::ONE_PHASE),
        panel(phases::ONE_PHASE, run(14.0, 0.0)),
        load("L", 1.0, load_types::LIGHTING_LOAD, 2300.0, run(3.5, 15.0)),
    ]);
    let (p, l) = (row(&drops, "P"), row(&drops, "L"));
    assert_eq!(p.length, None);
    assert_eq!(p.voltage_per_segment, None);
    assert_eq!(l.voltage_per_segment, Some(1.6721));
    assert_eq!(l.voltage_at_end_circuit, None);
    let note = "Total drop unknown: the length of P is not set";
    assert_eq!(p.notes, [note]);
    assert_eq!(l.notes, [note]);
}
