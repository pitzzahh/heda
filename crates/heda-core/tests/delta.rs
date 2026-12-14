//! 230 V three-phase 3-wire (delta) systems: PEC 2017 2.20.1.5(A) lists 230 V among
//! the nominal system voltages, and App. D Ex. D14 (fault current) and D15 (voltage
//! drop) are worked on one.

use heda_core::dispatch::dispatch;
use heda_core::model::{load_types, phases};
use heda_core::phases::{delta_line_currents, PairVa};
use heda_core::session::Session;
use heda_core::short_circuit::InterruptingRatingStatus;
use serde_json::{json, Value};

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} ≉ {expected} (± {tolerance})"
    );
}

fn root(extra: Value) -> Value {
    let mut form =
        json!({ "distribution_unit": "Transformer", "phase": phases::THREE_PHASE_DELTA });
    form.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json!({ "id": "root", "node_type": "root", "highest_unit_form": form })
}

fn node(base: Value, extra: Value) -> Value {
    let mut node =
        json!({ "conductor_sets": 1, "conductor_qty": 3, "conduit_type": "PVC", "kaic": "5" });
    let fields = node.as_object_mut().unwrap();
    fields.extend(base.as_object().unwrap().clone());
    fields.extend(extra.as_object().unwrap().clone());
    node
}

fn panel(id: &str, parent: &str, circuit: f64, phase: &str, extra: Value) -> Value {
    node(
        json!({
            "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": circuit,
            "panel_data": { "name": id, "phase": phase, "ambient_temperature": 30 }
        }),
        extra,
    )
}

fn load(id: &str, parent: &str, circuit: f64, load_type: &str, varies: f64, extra: Value) -> Value {
    node(
        json!({
            "id": id, "node_type": "load", "parent_id": parent, "circuit_number": circuit,
            "load_data": { "load_type": load_type, "quantity": 1, "varies": varies, "load_description": id }
        }),
        extra,
    )
}

fn lighting(id: &str, circuit: f64, va: f64) -> Value {
    load(id, "P", circuit, load_types::LIGHTING_LOAD, va, json!({}))
}

fn open(nodes: Vec<Value>) -> (Session, heda_core::session::Computed) {
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).expect("open");
    (session, computed)
}

fn delta_panel() -> Value {
    panel("P", "root", 1.0, phases::THREE_PHASE_DELTA, json!({}))
}

#[test]
fn single_phase_loads_take_line_pairs_by_circuit_number() {
    // heda's rotation (PEC leaves it to the designer): 1–2 → AB, 3–4 → BC, 5–6 → CA.
    let (_, computed) = open(vec![
        root(json!({})),
        delta_panel(),
        lighting("a", 1.0, 100.0),
        lighting("b", 3.0, 100.0),
        lighting("c", 5.0, 100.0),
        load(
            "d",
            "P",
            7.0,
            load_types::LIGHTING_LOAD,
            100.0,
            json!({ "phase_assignment": "CA" }),
        ),
        // A wye phase stored on a delta circuit (a moved node) falls back to its pair.
        load(
            "e",
            "P",
            9.0,
            load_types::LIGHTING_LOAD,
            100.0,
            json!({ "phase_assignment": "A" }),
        ),
    ]);
    let phase = |id: &str| computed.rows[id].phase.clone();
    assert_eq!(
        [phase("a"), phase("b"), phase("c"), phase("d"), phase("e")],
        ["AB", "BC", "CA", "CA", "BC"]
    );
    assert_eq!(computed.rows["a"].voltage, 230.0);
}

#[test]
fn three_phase_loads_run_at_230_v_line_to_line() {
    let (_, computed) = open(vec![
        root(json!({})),
        delta_panel(),
        load(
            "m",
            "P",
            1.0,
            load_types::THREE_P_MOTOR_RATED_CURRENT,
            20.0,
            json!({}),
        ),
        load(
            "e",
            "P",
            3.0,
            load_types::THREE_P_EQUIPMENT,
            6_000.0,
            json!({}),
        ),
    ]);
    // D15's 20 A motor: VA = 1.732 × 230 V × 20 A = 7 967.2 VA, and back to 20 A.
    let motor = &computed.rows["m"];
    close(motor.va, 7_967.2, 1e-9);
    assert_eq!(
        (motor.current, motor.voltage, motor.phase.as_str()),
        (20.0, 230.0, "ABC")
    );
    // 6 000 VA ÷ (230 V × 1.732) = 15.06 A.
    assert_eq!(computed.rows["e"].current, 15.06);
    assert_eq!(computed.rows["P"].voltage, 230.0);
}

#[test]
fn a_balanced_delta_panel_carries_the_three_phase_current() {
    let (_, computed) = open(vec![
        root(json!({})),
        delta_panel(),
        lighting("ab", 1.0, 23_000.0),
        lighting("bc", 3.0, 23_000.0),
        lighting("ca", 5.0, 23_000.0),
    ]);
    let row = &computed.rows["P"];
    let pairs = row.pair_va.unwrap();
    assert_eq!(
        (pairs.AB, pairs.BC, pairs.CA),
        (23_000.0, 23_000.0, 23_000.0)
    );
    // Each pair carries 23 000 / 230 = 100 A, each line √3 × 100 = 173.21 A, which is
    // the three-phase formula: 69 000 VA ÷ (230 V × 1.732) = 173.21 A.
    let lines = row.line_current.unwrap();
    assert_eq!((lines.A, lines.B, lines.C), (173.21, 173.21, 173.21));
    assert_eq!(row.balanced_current, Some(173.21));
    assert_eq!(row.current, 173.21);
    assert_eq!(row.unbalance, Some(0.0));
}

#[test]
fn an_unbalanced_delta_panel_sizes_on_its_most_loaded_line() {
    let (_, computed) = open(vec![
        root(json!({})),
        delta_panel(),
        lighting("ab", 1.0, 23_000.0),
        lighting("bc", 3.0, 20_700.0),
        lighting("ca", 5.0, 14_400.0),
    ]);
    let row = &computed.rows["P"];
    // Pair currents I_AB = 100 A, I_BC = 90 A, I_CA = 62.609 A, 120° apart:
    // I_A = √(100² + 62.609² + 100 × 62.609) = 142.06 A
    // I_B = √(90² + 100² + 90 × 100) = √27 100 = 164.62 A
    // I_C = √(62.609² + 90² + 62.609 × 90) = 132.87 A
    let lines = row.line_current.unwrap();
    assert_eq!((lines.A, lines.B, lines.C), (142.06, 164.62, 132.87));
    // Balanced: 58 100 VA ÷ (230 V × 1.732) = 145.85 A, below line B.
    assert_eq!(row.balanced_current, Some(145.85));
    assert_eq!(row.current, 164.62);
    // 1.25 × 164.62 A = 205.8 A → 225 A breaker (PEC 2017 Table 2.40.1.6(A)).
    assert_eq!(row.at, 225.0);
    // Average 58 100 / 3 = 19 366.67 VA; CA is furthest off, 4 966.67 VA: 25.65 %.
    assert_eq!(row.unbalance, Some(25.65));
}

#[test]
fn d15_voltage_drop_on_a_230_v_three_phase_system() {
    // PEC 2017 App. D Ex. D15: a 20 A motor 30.5 m from a panelboard drawing 295 A,
    // 15.2 m from the 230 V transformer, steel conduit. Z = √(R² + X²) per 305 m from
    // Table 10.1.1.9: 250 mm² √(0.029² + 0.048²), 5.5 mm² √(1.2² + 0.063²).
    let feeder_z = (0.029_f64.powi(2) + 0.048_f64.powi(2)).sqrt();
    let branch_z = (1.2_f64.powi(2) + 0.063_f64.powi(2)).sqrt();
    let motor_va = 1.732 * 230.0 * 20.0;
    // The rest of the panel's 295 A, as one balanced three-phase load.
    let other_va = 295.0 * 230.0 * 1.732 - motor_va;
    let mut session = Session::default();
    session
        .open(
            json!({}),
            vec![
                root(json!({})),
                panel(
                    "P",
                    "root",
                    1.0,
                    phases::THREE_PHASE_DELTA,
                    json!({ "length": 15.2, "overrided_z": feeder_z }),
                ),
                load(
                    "M",
                    "P",
                    1.0,
                    load_types::THREE_P_MOTOR_RATED_CURRENT,
                    20.0,
                    json!({ "length": 30.5, "overrided_z": branch_z }),
                ),
                load(
                    "X",
                    "P",
                    3.0,
                    load_types::THREE_P_EQUIPMENT,
                    other_va,
                    json!({ "length": 10 }),
                ),
            ],
        )
        .unwrap();
    let drops = session.voltage_drops();
    let row = |id: &str| drops.iter().find(|d| d.id == id).unwrap();
    // D15 Eq. (1), printed to three places; heda shows four.
    // (a) 1.732 × 295 × √(0.029² + 0.048²) × 15.2 / 305 = 1.42797 V: "1.428 volt".
    assert_eq!(row("P").voltage_per_segment, Some(1.428));
    // "Voltage at panelboard: V = 230 - 1.428 = 228.572 volts".
    assert_eq!(row("P").voltage_at_receiving_end, Some(230.0 - 1.428));
    // (b) 1.732 × 20 × √(1.2² + 0.063²) × 30.5 / 305 = 4.162525 V: "4.163 volts".
    assert_eq!(row("M").voltage_per_segment, Some(4.1625));
    // "(1.428 + 4.163) / 230 × 100 = 2.43 %" at the motor terminals.
    assert_eq!(
        row("M")
            .percent_voltage_drop
            .map(|p| (p * 100.0).round() / 100.0),
        Some(2.43)
    );
}

/// D15's panel and motor, with `feeder` and `motor` fields added to their nodes.
fn d15(feeder: Value, motor: Value) -> Session {
    let feeder_z = (0.029_f64.powi(2) + 0.048_f64.powi(2)).sqrt();
    let branch_z = (1.2_f64.powi(2) + 0.063_f64.powi(2)).sqrt();
    let motor_va = 1.732 * 230.0 * 20.0;
    let other_va = 295.0 * 230.0 * 1.732 - motor_va;
    let mut feeder_fields = json!({ "length": 15.2, "overrided_z": feeder_z });
    feeder_fields
        .as_object_mut()
        .unwrap()
        .extend(feeder.as_object().unwrap().clone());
    let mut motor_fields = json!({ "length": 30.5, "overrided_z": branch_z });
    motor_fields
        .as_object_mut()
        .unwrap()
        .extend(motor.as_object().unwrap().clone());
    let mut session = Session::default();
    session
        .open(
            json!({}),
            vec![
                root(json!({})),
                panel("P", "root", 1.0, phases::THREE_PHASE_DELTA, feeder_fields),
                load(
                    "M",
                    "P",
                    1.0,
                    load_types::THREE_P_MOTOR_RATED_CURRENT,
                    20.0,
                    motor_fields,
                ),
                load(
                    "X",
                    "P",
                    3.0,
                    load_types::THREE_P_EQUIPMENT,
                    other_va,
                    json!({ "length": 10 }),
                ),
            ],
        )
        .unwrap();
    session
}

#[test]
fn parallel_sets_divide_the_d15_feeder_drop() {
    // PEC 2017 App. D Ex. D15 Eq. (1), VD = k·I·Z, with the feeder run as two parallel
    // sets: Table 10.1.1.9's Z is per conductor, and n equal conductors in parallel
    // (PEC 2017 3.10.2.1(H)) carry I/n each, so the run's Z is Z/n. As the short-circuit study
    // divides it (short_circuit::conductor_impedance_ohm).
    let mut session = d15(json!({ "conductor_sets": 2 }), json!({}));
    let feeder_z = (0.029_f64.powi(2) + 0.048_f64.powi(2)).sqrt();
    let expected = 1.732 * 295.0 * feeder_z * 15.2 / 305.0 / 2.0;
    let drops = session.voltage_drops();
    let p = drops.iter().find(|d| d.id == "P").unwrap();
    // Half of D15's 1.428 V: 0.714 V.
    assert_eq!(p.voltage_per_segment, Some((expected * 1e4).round() / 1e4));
    assert_eq!(p.voltage_per_segment, Some(0.714));
}

#[test]
fn d15_without_an_override_reads_the_effective_z_column_of_its_conduit() {
    // PEC 2017 Ch. 10 Table 10.1.1.9 (PDF p. 967), effective Z at 0.85 PF, uncoated copper,
    // Ω per 305 m, PVC / aluminum / steel conduit: 250 mm² 0.043 / 0.048 / 0.050,
    // 5.5 mm² 1.1 in all three. D15's feeder VD = 1.732 × 295 × Z × 15.2 / 305.
    for (conduit, feeder_z) in [("PVC", 0.043), ("Aluminum", 0.048), ("Steel", 0.050)] {
        let run = |size: f64| json!({ "overrided_z": null, "overrided_conductor_size": size, "conduit_type": conduit });
        let mut session = d15(run(250.0), run(5.5));
        let drops = session.voltage_drops();
        let row = |id: &str| drops.iter().find(|d| d.id == id).unwrap();
        assert_eq!(row("P").z, Some(feeder_z), "{conduit}");
        let expected = 1.732 * 295.0 * feeder_z * 15.2 / 305.0;
        assert_eq!(
            row("P").voltage_per_segment,
            Some((expected * 1e4).round() / 1e4)
        );
        assert_eq!(row("M").z, Some(1.1), "{conduit}");
    }
}

#[test]
fn d15_by_the_default_method_uses_note_2s_effective_z() {
    // PEC 2017 App. D Ex. D15 without the |Z| override: heda's default is Table 10.1.1.9's
    // effective Z at 0.85 PF in steel conduit (PDF p. 967, Note 2), 250 mm² 0.050 and
    // 5.5 mm² 1.1 Ω per 305 m, where D15 uses |R + jXL| = 0.0561 and 1.2017.
    let steel = |size: f64| json!({ "overrided_z": null, "overrided_conductor_size": size, "conduit_type": "Steel" });
    let mut session = d15(steel(250.0), steel(5.5));
    let drops = session.voltage_drops();
    let row = |id: &str| drops.iter().find(|d| d.id == id).unwrap();
    // (a) 1.732 × 295 × 0.050 × 15.2 / 305 = 1.27322 V (D15: 1.428 V).
    assert_eq!(row("P").voltage_per_segment, Some(1.2732));
    // (b) 1.732 × 20 × 1.1 × 30.5 / 305 = 3.8104 V (D15: 4.163 V).
    assert_eq!(row("M").voltage_per_segment, Some(3.8104));
    // (1.2732 + 3.8104) / 230 × 100 = 2.21 % at the motor (D15: 2.43 %).
    assert_eq!(
        row("M")
            .percent_voltage_drop
            .map(|p| (p * 100.0).round() / 100.0),
        Some(2.21)
    );
}

/// PEC 2017 Table 10.1.1.9 Note 2 (PDF p. 967, printed 942): "Ze = R × PF + XL
/// sin[arccos(PF)]" from the table's R and XL for a power factor other than 0.85.
#[test]
fn a_circuit_power_factor_takes_note_2s_effective_z() {
    use heda_core::tables::{effective_z_at, Conduit};
    // 250 mm² copper in steel conduit, R 0.029, XL 0.048: at 0.8 PF 0.0232 + 0.0288 = 0.052.
    let at_0_8 = effective_z_at(250.0, Conduit::Steel, Some(0.8)).unwrap();
    close(at_0_8, 0.052, 5e-4);
    // At 0.85 the formula gives 0.0499, the table's 0.050 within its rounding; heda reads
    // the column there, and without a power factor.
    let (r, x) = heda_core::tables::resistance_reactance(250.0, Conduit::Steel).unwrap();
    close(r * 0.85 + x * 0.85_f64.acos().sin(), 0.050, 5e-4);
    assert_eq!(
        effective_z_at(250.0, Conduit::Steel, Some(0.85)),
        Some(0.05)
    );
    assert_eq!(effective_z_at(250.0, Conduit::Steel, None), Some(0.05));
    // 5.5 mm² in steel, R 1.2, XL 0.063: the column's 1.1 at 0.85; at 1.0 PF just R.
    close(
        effective_z_at(5.5, Conduit::Steel, Some(1.0)).unwrap(),
        1.2,
        1e-9,
    );
    // A stored power factor sets the run's Z in the drop: D15's feeder at 0.8 PF.
    let steel = json!({ "overrided_z": null, "overrided_conductor_size": 250.0,
        "conduit_type": "Steel", "power_factor": 0.8 });
    let mut session = d15(steel, json!({}));
    let drops = session.voltage_drops();
    let p = drops.iter().find(|d| d.id == "P").unwrap();
    close(p.z.unwrap(), 0.052, 5e-4);
}

#[test]
fn notes_drops_over_the_3_and_5_percent_the_fpns_recommend() {
    // PEC 2017 2.10.2.2(A) FPN No. 4 (PDF p. 65) and 2.15.1.2(A)(1) FPN No. 2 (PDF p. 74):
    // no more than 3 % on a branch circuit or feeder, 5 % on both to the farthest outlet.
    let notes = |session: &mut Session, id: &str| {
        let drops = session.voltage_drops();
        drops.iter().find(|d| d.id == id).unwrap().notes.clone()
    };
    // D15 as printed: 0.62 % + 1.81 % = 2.43 %, nothing to note.
    let mut session = d15(json!({}), json!({}));
    assert!(notes(&mut session, "P").is_empty());
    assert!(notes(&mut session, "M").is_empty());
    // The motor run doubled to 61 m: 8.325 V / 230 = 3.62 % on the branch, 4.24 % in all.
    let mut session = d15(json!({}), json!({ "length": 61 }));
    assert_eq!(
        notes(&mut session, "M"),
        ["Branch circuit drop over 3 % (2.10.2.2(A) FPN No. 4)"]
    );
    // The feeder at 91.2 m: 8.568 V = 3.73 %; at the motor 3.73 % + 1.81 % = 5.53 %.
    let mut session = d15(json!({ "length": 91.2 }), json!({}));
    assert_eq!(
        notes(&mut session, "P"),
        ["Feeder drop over 3 % (2.15.1.2(A)(1) FPN No. 2)"]
    );
    assert_eq!(
        notes(&mut session, "M"),
        ["Total drop over 5 % (2.10.2.2(A) FPN No. 4)"]
    );
}

#[test]
fn the_at_as_current_switch_drives_the_drop_it_shows() {
    // D15's 20 A motor with the switch on: Table 4.30.4.2 gives 250 % × 20 = 50 A, a
    // standard rating (Table 2.40.1.6(A)). The row shows 50 A, so D15 Eq. (1) runs on
    // 50 A: 1.732 × 50 × √(1.2² + 0.063²) × 30.5 / 305.
    let mut session = d15(json!({}), json!({ "is_at_used_as_currents_value": true }));
    let branch_z = (1.2_f64.powi(2) + 0.063_f64.powi(2)).sqrt();
    let drops = session.voltage_drops();
    let m = drops.iter().find(|d| d.id == "M").unwrap();
    assert_eq!(m.current, 50.0);
    let expected = 1.732 * 50.0 * branch_z * 30.5 / 305.0;
    assert_eq!(m.voltage_per_segment, Some((expected * 1e4).round() / 1e4));
}

#[test]
fn d14_fault_at_the_230_v_transformer_bus_is_14_972_a() {
    // PEC 2017 App. D Ex. D14: 300 kVA bank at 5 % on a 1 000 MVA line, 230 V 3-phase.
    // pu Z = 300 / 1 000 000 + 0.05 = 0.0503; I = (1 / 0.0503) × 300 000 / (1.732 × 230).
    let mut session = Session::default();
    let source =
        json!({ "utility_sc_kva": 1_000_000, "transformer_kva": 300, "transformer_z_percent": 5 });
    session
        .open(json!({}), vec![root(source), delta_panel()])
        .unwrap();
    let rows = session.short_circuits();
    assert_eq!(rows[0].supply_fault_current.unwrap().round(), 14_972.0);
    // Step 9.5 (PDF p. 1081, printed 1055): asymmetrical = symmetrical × 1.25. D14 prints
    // no asymmetrical value, so this is 14 972 × 1.25 = 18 715 A; the breaker is still
    // rated on the symmetrical 14 972 A ("not less than 15000 AIC symmetrical", 10.1).
    assert_eq!(
        rows[0].supply_fault_current_asymmetrical.unwrap().round(),
        18_715.0
    );
}

#[test]
fn d14_rates_breakers_on_the_symmetrical_fault_current() {
    // A 16 kA breaker on D14's bus: at least the symmetrical 14 972 A (10.1), though under
    // the asymmetrical 18 715 A, so it is rated enough.
    let mut session = Session::default();
    let source =
        json!({ "utility_sc_kva": 1_000_000, "transformer_kva": 300, "transformer_z_percent": 5 });
    let breaker = panel(
        "P",
        "root",
        1.0,
        phases::THREE_PHASE_DELTA,
        json!({ "kaic": "16" }),
    );
    session
        .open(json!({}), vec![root(source), breaker])
        .unwrap();
    let rows = session.short_circuits();
    assert_eq!(rows[0].status, InterruptingRatingStatus::Ok);
}

#[test]
fn d14_system_through_the_engine_faults_b_and_c() {
    // PEC 2017 App. D Ex. D14 (PDF p. 1080-1082): a 300 kVA 230 V bank at 5 % on a
    // 1 000 MVA line. Off its bus: feeders w1 and w2 to the "100 kVA motors" M1 and M2,
    // and line B-C, all 3 × 250 mm² THW in steel conduit, 30.4 m. Step 8 gives 0.75 pu per
    // 100 kVA motor; the 10.2 diagram puts 0.375 pu on each feeder, so each feeder carries
    // two: 2 × 100 kVA = 1.732 × 230 V × I × 2.
    let source =
        json!({ "utility_sc_kva": 1_000_000, "transformer_kva": 300, "transformer_z_percent": 5 });
    let run = json!({ "overrided_conductor_size": 250, "length": 30.4, "conduit_type": "Steel" });
    let motor_amps = 100_000.0 / (1.732 * 230.0);
    let motor = |id: &str, circuit: f64| {
        let mut node = load(
            id,
            "root",
            circuit,
            load_types::THREE_P_MOTOR_RATED_CURRENT,
            motor_amps,
            run.clone(),
        );
        node["load_data"]["quantity"] = json!(2);
        node
    };
    let (mut session, _) = open(vec![
        root(source),
        motor("M1", 1.0),
        motor("M2", 2.0),
        panel("C", "root", 3.0, phases::THREE_PHASE_DELTA, run.clone()),
    ]);
    let rows = session.short_circuits();
    let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();

    // Step 8 / 10.2: Zm = 300 / (200 / 0.25) = 0.375 pu per feeder.
    close(row("M1").motor_z_pu.unwrap(), 0.375, 1e-9);
    // Step 7: D14 takes Z = 0.00546 Ω from a handbook; heda takes R + jXL of Table
    // 10.1.1.9's steel columns, (0.029, 0.048) × 30.4 / 305 in ohms, i.e.
    // Zw = (0.016392, 0.027132) pu, |Zw| = 0.03170 pu (D14: 0.031).
    let scale = 30.4 / 305.0 / (0.230 * 0.230) * 0.3;
    let (zw_r, zw_x) = (0.029 * scale, 0.048 * scale);
    close(row("C").conductor_z_pu, f64::hypot(zw_r, zw_x), 1e-9);
    let amps = |z: f64| 300_000.0 / (1.732 * 230.0) / z;

    // 10.2, fault at "b" on the bus (breaker C's line terminals). D14 steps 7/9.3 add
    // |Z| arithmetically (the book's 18 687 A with its 0.031 pu feeders); heda adds
    // phasors, the correct physics and never less: with the source a pure reactance,
    // 1/Zb = 1/(0.0503j) + 2/(Zw + 0.375j), Zb = (0.000328 + 0.040245j) pu,
    // |Zb| = 0.040247 pu, 18 712 A.
    let branch = (zw_r, zw_x + 0.375);
    let d = branch.0 * branch.0 + branch.1 * branch.1;
    let y = (2.0 * branch.0 / d, 2.0 * -branch.1 / d - 1.0 / 0.0503);
    let y_mag = f64::hypot(y.0, y.1);
    let zb = 1.0 / y_mag;
    let zb_complex = (y.0 / (y_mag * y_mag), -y.1 / (y_mag * y_mag));
    close(row("C").supply_z_pu.unwrap(), zb, 1e-9);
    let b = row("C").supply_fault_current.unwrap();
    close(b, amps(zb), 0.01);
    close(b, 18_712.0, 1.0);
    assert!(b >= 18_687.0, "phasor sum is never under the book's figure");
    // Breaker B ≥ 19 000 AIC.
    assert!(b <= 19_000.0);

    // 10.3, fault at "c", the end of line B-C: Zt = Zb + Zw as phasors,
    // (0.016720 + 0.067377j) pu, |Zt| = 0.069421 pu, 10 848 A. D14 prints "1100 A"; its
    // own 0.0713 pu gives 10 562 A, so heda's phasor value stands above the book's.
    let c = row("C").node_fault_current.unwrap();
    close(
        c,
        amps(f64::hypot(zb_complex.0 + zw_r, zb_complex.1 + zw_x)),
        0.01,
    );
    close(c, 10_848.0, 1.0);
    assert!(c >= 10_562.0, "phasor sum is never under the book's figure");
    // Breaker C ≥ 11 000 AIC.
    assert!(c <= 11_000.0);
}

#[test]
fn d14_as_described_one_motor_a_feeder_through_the_engine() {
    // PEC 2017 App. D Ex. D14 (PDF p. 1080-1082, printed 1054-1056) as its text describes
    // it: one 100 kVA motor on each of w1 and w2, step 8's 0.75 pu. Phasor sum (see the
    // test above): 1/Zb = 1/(0.0503j) + 2/(Zw + 0.75j), Zb = (0.000108 + 0.044537j) pu,
    // |Zb| = 0.044537 pu, 16 909 A at b; Zt = Zb + Zw = (0.016500 + 0.071669j) pu,
    // |Zt| = 0.073544 pu, 10 240 A at c. The book's arithmetic-|Z| figures (16 900 A,
    // 9 967 A with its 0.031 pu; tests/short_circuit.rs) stand below heda's.
    let source =
        json!({ "utility_sc_kva": 1_000_000, "transformer_kva": 300, "transformer_z_percent": 5 });
    let run = json!({ "overrided_conductor_size": 250, "length": 30.4, "conduit_type": "Steel" });
    let motor_amps = 100_000.0 / (1.732 * 230.0);
    let motor = |id: &str, circuit: f64| {
        load(
            id,
            "root",
            circuit,
            load_types::THREE_P_MOTOR_RATED_CURRENT,
            motor_amps,
            run.clone(),
        )
    };
    let (mut session, _) = open(vec![
        root(source),
        motor("M1", 1.0),
        motor("M2", 2.0),
        panel("C", "root", 3.0, phases::THREE_PHASE_DELTA, run.clone()),
    ]);
    let rows = session.short_circuits();
    let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
    close(row("M1").motor_z_pu.unwrap(), 0.75, 1e-9);
    let b = row("C").supply_fault_current.unwrap();
    close(b, 16_909.2, 0.05);
    assert!(b >= 16_900.0, "phasor sum is never under the book's figure");
    let c = row("C").node_fault_current.unwrap();
    close(c, 10_240.0, 0.05);
    assert!(c >= 9_967.0, "phasor sum is never under the book's figure");
}

/// PEC 2017 App. D Ex. D15 (PDF p. 1083, printed 1057) takes the 5.5 mm² branch in steel
/// conduit at R 1.2, XL 0.063 Ω per 305 m, Table 10.1.1.9 (PDF p. 967, printed 942): the
/// engine's table holds them, and |R + jXL| from it gives D15's 4.163 V.
#[test]
fn d15_reads_its_5_5_mm2_steel_r_and_x_from_table_10_1_1_9() {
    use heda_core::tables::{resistance_reactance, Conduit};
    let (r, x) = resistance_reactance(5.5, Conduit::Steel).unwrap();
    assert_eq!((r, x), (1.2, 0.063));
    let mut session = d15(json!({}), json!({ "overrided_z": r.hypot(x) }));
    let drops = session.voltage_drops();
    let m = drops.iter().find(|d| d.id == "M").unwrap();
    // 1.732 × 20 × √(1.2² + 0.063²) × 30.5 / 305 = 4.162525 V.
    assert_eq!(m.voltage_per_segment, Some(4.1625));
}

#[test]
fn a_line_to_line_panel_on_delta_never_shows_less_than_its_bolted_fault() {
    // A single-phase panel on a 230 V delta bus can only fault line to line. With D14's
    // source (Zs per line) and the run's one-way Zc from Table 10.1.1.9, the bolted
    // line-to-line fault is 230 / (2·(Zs + Zc)). The study shows the three-phase value at
    // Zs + Zc, 230 / (√3·(Zs + Zc)), which is never less, so a breaker in the panel is
    // checked against at least the current available at its line terminals (PEC 2017
    // 1.10.1.9).
    let source =
        json!({ "utility_sc_kva": 1_000_000, "transformer_kva": 300, "transformer_z_percent": 5 });
    let feeder = json!({
        "conductor_qty": 2, "pole": "2", "phase_assignment": "AB", "length": 20,
        "overrided_conductor_size": 30, "kaic": 25
    });
    let mut session = Session::default();
    session
        .open(
            json!({}),
            vec![
                root(source),
                panel("P", "root", 1.0, phases::ONE_PHASE, feeder),
                load(
                    "L",
                    "P",
                    1.0,
                    load_types::LIGHTING_LOAD,
                    2_000.0,
                    json!({ "conductor_qty": 2, "phase_assignment": "AB", "length": 10 }),
                ),
            ],
        )
        .unwrap();
    let rows = session.short_circuits();
    let l = rows.iter().find(|r| r.id == "L").unwrap();
    let z_base = 0.230_f64.powi(2) / 0.300;
    let zs = (300.0 / 1_000_000.0 + 0.05) * z_base;
    let zc = heda_core::short_circuit::conductor_impedance_ohm(30.0, Some("PVC"), 20.0, 1.0, false)
        .unwrap();
    let line_to_line = 230.0 / (2.0 * (zs + zc));
    let shown = l.supply_fault_current.unwrap();
    assert!(shown >= line_to_line, "{shown} < {line_to_line}");
    // The shown value is the phasor three-phase fault at Zs + Zc: the source a pure
    // reactance, the 20 m run its Table 10.1.1.9 (R, XL) = (0.19, 0.045) Ω/305 m as a
    // phasor, |Zs + Zc| = 0.0975 pu against the arithmetic-|Z| 0.1229 pu (6 127 A), so
    // the study reads higher, 7 732 A, and still never less than the bolted fault.
    let (r, x) = heda_core::short_circuit::conductor_impedance_complex_ohm(
        30.0,
        Some("PVC"),
        20.0,
        1.0,
        false,
    )
    .unwrap();
    let zt_pu = f64::hypot(r / z_base, 300.0 / 1_000_000.0 + 0.05 + x / z_base);
    let three_phase = 300_000.0 / (1.732 * 230.0) / zt_pu;
    close(shown, three_phase, 1.0);
    assert!(shown > 230.0 / (3.0_f64.sqrt() * (zs + zc)));
    // Above the unmarked breaker's 5 kA (PEC 2017 2.40.7.4(C)), so it is flagged.
    assert!(line_to_line > 5_000.0);
    assert_ne!(
        l.status,
        heda_core::short_circuit::InterruptingRatingStatus::Ok
    );
}

#[test]
fn turning_a_panel_into_delta_recomputes_its_circuits() {
    let one_phase = panel("P", "root", 1.0, phases::ONE_PHASE, json!({}));
    let (mut session, computed) = open(vec![root(json!({})), one_phase, lighting("a", 1.0, 100.0)]);
    assert_eq!(computed.rows["a"].phase, "A");
    let changed = session.put(vec![delta_panel()]).unwrap();
    assert_eq!(changed.rows["a"].phase, "AB");
}

#[test]
fn balancing_a_delta_panel_assigns_line_pairs() {
    // All three on AB; the balancer spreads them largest first over AB, BC and CA.
    let on_ab = |id: &str, circuit: f64, va: f64| {
        load(
            id,
            "P",
            circuit,
            load_types::LIGHTING_LOAD,
            va,
            json!({ "phase_assignment": "AB" }),
        )
    };
    let (mut session, _) = open(vec![
        root(json!({})),
        delta_panel(),
        on_ab("small", 1.0, 1_000.0),
        on_ab("big", 2.0, 3_000.0),
        on_ab("mid", 3.0, 2_000.0),
    ]);
    let answer = dispatch(&mut session, "balance_panel", json!({ "panel_id": "P" })).unwrap();
    assert_eq!(
        answer,
        json!([["big", "AB"], ["mid", "BC"], ["small", "CA"]])
    );
}

#[test]
fn delta_rows_show_the_va_on_each_line_pair() {
    let (_, computed) = open(vec![
        root(json!({})),
        delta_panel(),
        lighting("a", 3.0, 1_000.0),
        load(
            "m",
            "P",
            4.0,
            load_types::THREE_P_EQUIPMENT,
            1_000.0,
            json!({}),
        ),
    ]);
    // Circuit 3 defaults to BC; a three-phase load puts a third on each pair.
    let a = computed.rows["a"].va;
    assert_eq!(computed.rows["a"].phase_loads, Some([None, Some(a), None]));
    let third = heda_core::num::round(computed.rows["m"].va / 3.0, 2);
    assert_eq!(computed.rows["m"].phase_loads, Some([Some(third); 3]));
}

#[test]
fn line_currents_equal_the_phasor_differences_of_the_pair_currents() {
    // Independent check of the closed form: I_AB at 0°, I_BC at −120°, I_CA at +120°
    // (same power factor on every pair), and each line carries the difference of its
    // two pairs, I_A = I_AB − I_CA, I_B = I_BC − I_AB, I_C = I_CA − I_BC.
    let phasor = |magnitude: f64, degrees: f64| {
        let radians = degrees.to_radians();
        (magnitude * radians.cos(), magnitude * radians.sin())
    };
    let length = |(x, y): (f64, f64), (u, w): (f64, f64)| (x - u).hypot(y - w);
    let mut seed: u64 = 0x2017;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64 * 50_000.0
    };
    for _ in 0..1_000 {
        let pair_va = PairVa {
            AB: next(),
            BC: next(),
            CA: next(),
        };
        let ab = phasor(pair_va.AB / 230.0, 0.0);
        let bc = phasor(pair_va.BC / 230.0, -120.0);
        let ca = phasor(pair_va.CA / 230.0, 120.0);
        let lines = delta_line_currents(pair_va);
        close(lines.A, length(ab, ca), 1e-9);
        close(lines.B, length(bc, ab), 1e-9);
        close(lines.C, length(ca, bc), 1e-9);
    }
}

#[test]
fn a_run_without_a_length_leaves_the_totals_below_it_incomplete() {
    // D15 with the feeder's length removed: the motor's own 4.1625 V still shows, but no
    // total to the motor does, and the row names the run that lacks it. A negative length
    // is no length.
    for feeder in [json!({ "length": null }), json!({ "length": -15.2 })] {
        let mut session = d15(feeder.clone(), json!({}));
        let drops = session.voltage_drops();
        let row = |id: &str| drops.iter().find(|d| d.id == id).unwrap().clone();
        let (p, m) = (row("P"), row("M"));
        assert_eq!(p.voltage_per_segment, None, "{feeder}");
        assert_eq!(m.voltage_per_segment, Some(4.1625));
        assert!(m.voltage_at_end_circuit.is_none() && m.percent_voltage_drop.is_none());
        let incomplete = "Total drop unknown: the length of P is not set";
        assert!(p.notes.iter().any(|n| n == incomplete), "{:?}", p.notes);
        assert!(m.notes.iter().any(|n| n == incomplete), "{:?}", m.notes);
    }
    // 2.10.2.2(A) FPN No. 4: what is known already past 5 % is still said. 100 m of the
    // motor branch is 1.732 × 20 × 1.2017 × 100 / 305 = 13.65 V, 5.93 % of 230 V.
    let mut session = d15(json!({ "length": null }), json!({ "length": 100 }));
    let drops = session.voltage_drops();
    let m = drops.iter().find(|d| d.id == "M").unwrap();
    assert!(
        m.notes.iter().any(|n| n.starts_with("Total drop over 5 %")),
        "{:?}",
        m.notes
    );
}
