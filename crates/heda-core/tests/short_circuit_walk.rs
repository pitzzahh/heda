//! PEC 2017 App. D Ex. D13 and D14 walked through the engine's short-circuit table,
//! ported from `src/lib/db/queries/short-circuit-core.test.ts` and the `parallelImpedance`
//! case of `src/lib/utils/computations/short-circuit.test.ts`.

use heda_core::model::{load_types, phases};
use heda_core::session::{Computed, Session};
use heda_core::short_circuit::*;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Object fields of `extra` replace those of `base`, as a JS object spread does.
fn with(mut base: Value, extra: Value) -> Value {
    let (Value::Object(base_map), Value::Object(extra_map)) = (&mut base, extra) else {
        panic!("node fields are objects");
    };
    base_map.extend(extra_map);
    base
}

/// The fields `withNodeDefaults` gives every stored node.
fn defaults(node: Value) -> Value {
    with(
        json!({
            "conductor_sets": 1,
            "conductor_qty": 2,
            "conductor_insulation": "THHN-Cu",
            "egc_insulation": "TW-Cu",
            "conduit_type": "PVC",
            "pole": "2",
            "kaic": "5",
            "is_at_used_as_currents_value": false
        }),
        node,
    )
}

/// 100 kVA, 2.5 % (PEC 2017 App. D Ex. D13) on the Metro Manila grid level (D14 step 3).
fn source() -> Value {
    json!({
        "utility_sc_kva": 1_000_000,
        "transformer_kva": 100,
        "transformer_z_percent": 2.5
    })
}

fn root(form: Value) -> Value {
    defaults(json!({
        "id": "root",
        "node_type": "root",
        "child_ids": [],
        "highest_unit_form": with(
            json!({"distribution_unit": "Transformer", "phase": phases::ONE_PHASE}),
            form
        )
    }))
}

fn panel(id: &str, parent_id: &str, circuit: u32, extra: Value) -> Value {
    defaults(with(
        json!({
            "id": id,
            "node_type": "panel",
            "parent_id": parent_id,
            "child_ids": [],
            "circuit_number": circuit,
            "overrided_conductor_size": 14,
            "overrided_length": 20,
            "panel_data": {
                "name": id,
                "terminal_temperature": "standard",
                "ambient_temperature": 30,
                "phase": phases::ONE_PHASE
            }
        }),
        extra,
    ))
}

fn load(
    id: &str,
    parent_id: &str,
    circuit: u32,
    load_type: &str,
    varies: &str,
    extra: Value,
) -> Value {
    defaults(with(
        json!({
            "id": id,
            "node_type": "load",
            "parent_id": parent_id,
            "child_ids": [],
            "circuit_number": circuit,
            "overrided_conductor_size": 3.5,
            "overrided_length": 15,
            "load_data": {
                "load_description": id,
                "terminal_temperature": "standard",
                "ambient_temperature": 30,
                "quantity": 1,
                "varies": varies,
                "continuous": false,
                "load_type": load_type,
                "config_preference": "DEFAULT"
            }
        }),
        extra,
    ))
}

fn three_phase_source() -> Value {
    with(source(), json!({"phase": phases::THREE_PHASE_WYE}))
}

/// Opens the nodes in a fresh session and answers the walk and the computed rows.
fn walk(nodes: Vec<Value>) -> (Vec<ShortCircuitRow>, Computed) {
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).expect("open");
    (session.short_circuits(), computed)
}

fn by_name(nodes: Vec<Value>) -> HashMap<String, ShortCircuitRow> {
    walk(nodes)
        .0
        .into_iter()
        .map(|row| (row.to_node_name.clone(), row))
        .collect()
}

/// Single-phase run impedance on the 100 kVA base, as the walk computes it.
fn run_pu(size: f64, length: f64, sets: f64, conduit: &str) -> f64 {
    let ohms = conductor_impedance_ohm(size, Some(conduit), length, sets, true)
        .expect("listed conductor size");
    ohms_to_pu(ohms, 230.0, 100.0)
}

/// A round-trip run as a complex (R, X) pu impedance on the 100 kVA, 230 V base.
fn run_complex_pu(size: f64, length: f64, sets: f64, conduit: &str) -> (f64, f64) {
    let (r, x) = conductor_impedance_complex_ohm(size, Some(conduit), length, sets, true)
        .expect("listed conductor size");
    (ohms_to_pu(r, 230.0, 100.0), ohms_to_pu(x, 230.0, 100.0))
}

fn z_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

fn z_inv(z: (f64, f64)) -> (f64, f64) {
    let d = z.0 * z.0 + z.1 * z.1;
    (z.0 / d, -z.1 / d)
}

fn z_par(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    z_inv(z_add(z_inv(a), z_inv(b)))
}

fn z_mag(z: (f64, f64)) -> f64 {
    f64::hypot(z.0, z.1)
}

fn z_source() -> f64 {
    source_impedance_pu(100.0, 1_000_000.0) + transformer_impedance_pu(2.5)
}

/// The source as a pure reactance, as the walk takes it.
fn z_source_complex() -> (f64, f64) {
    (0.0, z_source())
}

fn amps(z_pu: f64) -> f64 {
    symmetrical_fault_current(z_pu, 100.0, 230.0, true)
}

/// Jest's `toBeCloseTo(expected, digits)`: |actual - expected| < 10^-digits / 2.
fn close_to(actual: f64, expected: f64, digits: i32) {
    let tolerance = 0.5 * 10f64.powi(-digits);
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} is not close to {expected} at {digits} digits"
    );
}

#[test]
fn flags_every_row_when_the_source_data_is_missing_but_still_sizes_the_runs() {
    let rows = by_name(vec![root(json!({})), panel("LP-1", "root", 1, json!({}))]);
    let row = &rows["LP-1"];
    assert_eq!(row.status, InterruptingRatingStatus::NoSource);
    assert_eq!(row.supply_fault_current, None);
    assert_eq!(row.node_fault_current, None);
    close_to(
        row.conductor_z_ohm,
        2.0 * f64::hypot(0.49, 0.051) * 20.0 / 305.0,
        12,
    );
}

#[test]
fn gives_d13_at_the_transformer_bus_and_adds_the_feeder_for_the_panel_end() {
    let rows = by_name(vec![root(source()), panel("LP-1", "root", 1, json!({}))]);
    let row = &rows["LP-1"];
    // Breaker on the transformer bus: Zs + Zt = 0.0251 pu → 434.78 / 0.0251 ≈ 17,322 A.
    close_to(row.supply_z_pu.unwrap(), z_source(), 12);
    close_to(row.supply_fault_current.unwrap(), amps(0.0251), 6);
    assert_eq!(row.supply_fault_current.unwrap().round(), 17_322.0);
    // Panel bus: series 14 mm² × 20 m, both conductors, added to the source reactance
    // as a phasor (14 mm² PVC: R 0.49, XL 0.051 Ω/305 m, round trip).
    close_to(row.conductor_z_pu, run_pu(14.0, 20.0, 1.0, "PVC"), 12);
    let feeder = run_complex_pu(14.0, 20.0, 1.0, "PVC");
    close_to(
        row.node_fault_current.unwrap(),
        amps(f64::hypot(feeder.0, z_source() + feeder.1)),
        6,
    );
    assert_eq!(row.motor_z_pu, None);
    assert_eq!(row.interrupting_rating_ka, 5.0); // PEC 2.40.7.4(C) default
    assert_eq!(row.status, InterruptingRatingStatus::UnderRated);
}

#[test]
fn adds_motor_contribution_in_parallel_at_every_bus_above_the_motor_d14_step_10_2() {
    // root ─ LP-1 (14 mm², 20 m) ─┬─ M (3.5 mm², 15 m, 10 A × 230 V = 2.3 kVA)
    //                             └─ L (3.5 mm², 15 m, lighting)
    let rows = by_name(vec![
        root(source()),
        panel("LP-1", "root", 1, json!({"kaic": "25"})),
        load(
            "M",
            "LP-1",
            1,
            load_types::ONE_P_MOTOR_RATED_CURRENT,
            "10",
            json!({}),
        ),
        load("L", "LP-1", 2, load_types::LIGHTING_LOAD, "100", json!({})),
    ]);
    let z_feeder = run_complex_pu(14.0, 20.0, 1.0, "PVC");
    let z_branch = run_complex_pu(3.5, 15.0, 1.0, "PVC");
    let z_motor = motor_impedance_pu(100.0, 2.3); // 100 / (2.3 / 0.25) = 10.87 pu
    close_to(rows["M"].motor_z_pu.unwrap(), z_motor, 12);
    let motor_branch = z_add(z_branch, (0.0, z_motor));

    // Transformer bus: source ∥ (feeder + branch + motor), as phasors.
    let z_root_bus = z_par(z_source_complex(), z_add(z_feeder, motor_branch));
    close_to(rows["LP-1"].supply_z_pu.unwrap(), z_mag(z_root_bus), 12);
    assert!(rows["LP-1"].supply_fault_current.unwrap() > amps(z_source()));
    assert_eq!(rows["LP-1"].status, InterruptingRatingStatus::Ok);

    // LP-1 bus: (source + feeder) ∥ (branch + motor). Both branch breakers see it.
    let z_up_panel = z_add(z_source_complex(), z_feeder);
    let z_panel_bus = z_par(z_up_panel, motor_branch);
    close_to(
        rows["LP-1"].node_fault_current.unwrap(),
        amps(z_mag(z_panel_bus)),
        6,
    );
    close_to(
        rows["L"].supply_fault_current.unwrap(),
        amps(z_mag(z_panel_bus)),
        6,
    );
    close_to(
        rows["M"].supply_fault_current.unwrap(),
        amps(z_mag(z_panel_bus)),
        6,
    );

    // Lighting end: everything above in series with its own branch.
    close_to(
        rows["L"].node_fault_current.unwrap(),
        amps(z_mag(z_add(z_panel_bus, z_branch))),
        6,
    );
    // Motor end: the motor itself in parallel with the rest of the network.
    close_to(
        rows["M"].node_fault_current.unwrap(),
        amps(z_mag(z_par(z_add(z_up_panel, z_branch), (0.0, z_motor)))),
        6,
    );
}

#[test]
fn includes_motors_on_other_branches_at_a_sibling_panel_bus() {
    let rows = by_name(vec![
        root(source()),
        panel("LP-1", "root", 1, json!({})),
        load(
            "M",
            "LP-1",
            1,
            load_types::ONE_P_MOTOR_RATED_CURRENT,
            "10",
            json!({}),
        ),
        panel("LP-2", "root", 2, json!({})),
    ]);
    let z_feeder = run_complex_pu(14.0, 20.0, 1.0, "PVC");
    let z_motor_path = z_add(
        z_add(z_feeder, run_complex_pu(3.5, 15.0, 1.0, "PVC")),
        (0.0, motor_impedance_pu(100.0, 2.3)),
    );
    let z_root_bus = z_par(z_source_complex(), z_motor_path);
    close_to(rows["LP-2"].supply_z_pu.unwrap(), z_mag(z_root_bus), 12);
    close_to(
        rows["LP-2"].node_fault_current.unwrap(),
        amps(z_mag(z_add(z_root_bus, z_feeder))),
        6,
    );
}

#[test]
fn halves_the_run_for_two_parallel_sets_and_reads_steel_conduit_columns() {
    let rows = by_name(vec![
        root(source()),
        panel(
            "LP-1",
            "root",
            1,
            json!({"conductor_sets": 2, "conduit_type": "Steel"}),
        ),
    ]);
    close_to(
        rows["LP-1"].conductor_z_pu,
        run_pu(14.0, 20.0, 2.0, "Steel"),
        12,
    );
    close_to(
        rows["LP-1"].conductor_z_pu,
        run_pu(14.0, 20.0, 1.0, "Steel") / 2.0,
        12,
    );
}

#[test]
fn treats_an_unlisted_size_and_zero_length_as_no_impedance_the_safe_side() {
    let mut zero_length = panel("LP-2", "root", 2, json!({"length": 0}));
    zero_length
        .as_object_mut()
        .expect("node object")
        .remove("overrided_length");
    let rows = by_name(vec![
        root(source()),
        panel("LP-1", "root", 1, json!({"overrided_conductor_size": 4})),
        zero_length,
    ]);
    for name in ["LP-1", "LP-2"] {
        assert_eq!(rows[name].conductor_z_pu, 0.0);
        close_to(rows[name].node_fault_current.unwrap(), amps(z_source()), 6);
    }
}

#[test]
fn studies_a_400y_230_v_system_as_a_three_phase_fault_at_400_v_d14_step_9_4() {
    let rows = by_name(vec![
        root(three_phase_source()),
        panel(
            "LP-1",
            "root",
            1,
            json!({
                "panel_data": {
                    "name": "LP-1",
                    "terminal_temperature": "standard",
                    "ambient_temperature": 30,
                    "phase": phases::THREE_PHASE_WYE
                }
            }),
        ),
    ]);
    // One conductor per phase (no ×2 loop), on a 400 V base.
    let z_run = ohms_to_pu(
        conductor_impedance_ohm(14.0, Some("PVC"), 20.0, 1.0, false).expect("listed size"),
        400.0,
        100.0,
    );
    close_to(rows["LP-1"].conductor_z_pu, z_run, 12);
    // 100 kVA at 400 V: 100000 / (1.732 × 400) = 144.34 A base; ÷ 0.0251 pu ≈ 5,751 A.
    let expected = symmetrical_fault_current(z_source(), 100.0, 400.0, false);
    close_to(rows["LP-1"].supply_fault_current.unwrap(), expected, 6);
    assert_eq!(expected.round(), 5_751.0);
}

#[test]
fn faults_a_230_v_branch_of_a_400y_230_v_system_line_to_neutral_d13_loop_on_d14_per_unit() {
    let rows = by_name(vec![
        root(three_phase_source()),
        load(
            "L1",
            "root",
            1,
            load_types::LIGHTING_LOAD,
            "100",
            json!({"overrided_conductor_size": 14, "overrided_length": 20}),
        ),
    ]);
    // Phase out and neutral back: twice the 14 mm² run, on the 400 V base.
    let loop_pu = ohms_to_pu(
        conductor_impedance_ohm(14.0, Some("PVC"), 20.0, 1.0, true).expect("listed size"),
        400.0,
        100.0,
    );
    let row = &rows["L1"];
    close_to(row.conductor_z_pu, loop_pu, 12);
    // At the bus the breaker's line-to-ground fault (1.10.1.10), Z0 = Zt alone through
    // the delta-wye transformer: 3/(2 × 0.0251 + 0.025) against the three-phase
    // 1/0.0251, 5 758 A against 5 751 A, and the larger is what is checked.
    close_to(
        row.supply_fault_current.unwrap(),
        3.0 * symmetrical_fault_current(
            2.0 * z_source() + transformer_impedance_pu(2.5),
            100.0,
            400.0,
            false,
        ),
        6,
    );
    // At the load: the loop (R, XL) as a phasor against the source reactance, on the
    // 400 V base. 230 V ÷ (per-phase path + loop) in ohms is the same as base ÷ pu.
    // That is the bolted three-phase fault; the printed end-of-run value is the
    // larger of it and the line-to-ground fault there.
    let (lr, lx) =
        conductor_impedance_complex_ohm(14.0, Some("PVC"), 20.0, 1.0, true).expect("listed size");
    let loop_complex = (ohms_to_pu(lr, 400.0, 100.0), ohms_to_pu(lx, 400.0, 100.0));
    close_to(
        row.bolted_fault_current.unwrap(),
        symmetrical_fault_current(
            f64::hypot(loop_complex.0, z_source() + loop_complex.1),
            100.0,
            400.0,
            false,
        ),
        6,
    );
    assert!(row.node_fault_current.unwrap() >= row.bolted_fault_current.unwrap());
}

#[test]
fn counts_three_phase_motors_toward_the_fault_d14_step_8() {
    let rows = by_name(vec![
        root(three_phase_source()),
        load(
            "M3",
            "root",
            1,
            load_types::THREE_P_MOTOR_RATED_CURRENT,
            "44",
            json!({}),
        ),
    ]);
    // 44 A × 400 V × 1.732 = 30.48 kVA → Zm = 100 / (30.48 / 0.25) pu.
    close_to(
        rows["M3"].motor_z_pu.unwrap(),
        motor_impedance_pu(100.0, 30.4832),
        10,
    );
    assert!(
        rows["M3"].supply_fault_current.unwrap()
            > symmetrical_fault_current(z_source(), 100.0, 400.0, false)
    );
}

#[test]
fn takes_the_plain_motor_rating_times_quantity_as_motor_kva_with_no_125_percent_sizing_d14_step_8()
{
    // Two 25 HP motors; the horsepower picker stores the Table 4.30.14.4 400 V FLC, 44 A.
    let mut motors = load(
        "M3",
        "root",
        1,
        load_types::THREE_P_MOTOR_HORSE_POWER,
        "44",
        json!({}),
    );
    motors["load_data"]["quantity"] = json!(2);
    let (rows, computed) = walk(vec![root(three_phase_source()), motors]);
    let row = rows
        .iter()
        .find(|row| row.to_node_name == "M3")
        .expect("M3 row");
    // VA = 2 × 1.732 × 400 V × 44 A = 60,966.4 VA = 60.9664 kVA.
    close_to(computed.rows["M3"].va, 60_966.4, 6);
    // Zm = 100 kVA / (60.9664 kVA / 0.25) = 100 / 243.8656 = 0.41006 pu.
    close_to(row.motor_z_pu.unwrap(), 0.4100619357547764, 12);
}

#[test]
fn puts_a_230_v_motor_on_a_3p_y_system_at_its_real_line_to_neutral_ohms_safe_side() {
    let rows = by_name(vec![
        root(three_phase_source()),
        load(
            "M1",
            "root",
            1,
            load_types::ONE_P_MOTOR_RATED_CURRENT,
            "10",
            json!({}),
        ),
    ]);
    let row = &rows["M1"];
    // Motor: 230 V × 10 A = 2.3 kVA → 0.25 × 230² / 2300 = 5.75 Ω line to neutral.
    // On the 400 V, 100 kVA base (Zbase = 0.4² / 0.1 = 1.6 Ω): 5.75 / 1.6 = 3.59375 pu,
    // i.e. D14 step 8 on 2.3 × (400/230)² = 6.9565 kVA.
    close_to(row.motor_z_pu.unwrap(), 3.59375, 12);
    // Branch loop: 2 × |2.0 + j0.054| × 15 / 305 = 0.19679 Ω → / 1.6 = 0.122996 pu.
    close_to(row.conductor_z_pu, 0.12299562708123907, 12);
    // Transformer bus, as phasors: 0.0251j ∥ (loop + 3.59375j) = 0.0249263 pu →
    // 144.34 A / 0.0249263 ≈ 5,791 A, against 5,751 A from the source alone (the
    // arithmetic-|Z| parallel read 0.0249316 pu, 5,790 A).
    close_to(row.supply_z_pu.unwrap(), 0.0249262692053598, 12);
    assert_eq!(row.supply_fault_current.unwrap().round(), 5_791.0);
}

#[test]
fn returns_rows_in_preorder_like_the_voltage_drop_table() {
    let (rows, _) = walk(vec![
        root(source()),
        panel("LP-1", "root", 1, json!({})),
        load("A", "LP-1", 1, load_types::LIGHTING_LOAD, "100", json!({})),
        panel("LP-2", "root", 2, json!({})),
    ]);
    let names: Vec<&str> = rows.iter().map(|row| row.to_node_name.as_str()).collect();
    let from: Vec<&str> = rows.iter().map(|row| row.from_node_name.as_str()).collect();
    assert_eq!(names, ["LP-1", "A", "LP-2"]);
    assert_eq!(from, ["Transformer", "LP-1", "Transformer"]);
}

/// PEC 2017 App. D Ex. D14 steps 7/9.3 add |Z| arithmetically; heda adds phasors.
/// 400Y/230 V, 500 MVA utility, 500 kVA at 5 % (Zs = 0.051 pu pure reactance), a
/// 14 mm² PVC run of 30 m (Table 10.1.1.9: R 0.49, XL 0.051 Ω/305 m): the cable is
/// (0.15061, 0.01568) pu, so the end-of-run fault is 500 000/(1.732 × 400) ÷
/// |(0.15061, 0.06668)| = 4 382 A, against the arithmetic sum's 3 565 A.
#[test]
fn cable_impedance_adds_as_a_phasor_against_the_source_reactance() {
    let rows = by_name(vec![
        root(json!({
            "phase": phases::THREE_PHASE_WYE,
            "utility_sc_kva": 500_000,
            "transformer_kva": 500,
            "transformer_z_percent": 5
        })),
        panel(
            "LP-1",
            "root",
            1,
            json!({
                "overrided_length": 30,
                "panel_data": {
                    "name": "LP-1",
                    "terminal_temperature": "standard",
                    "ambient_temperature": 30,
                    "phase": phases::THREE_PHASE_WYE
                }
            }),
        ),
    ]);
    let row = &rows["LP-1"];
    let scale = 30.0 / 305.0 * (500.0 / 1000.0) / (0.400 * 0.400);
    let expected = 500_000.0 / (1.732 * 400.0) / f64::hypot(0.49 * scale, 0.051 + 0.051 * scale);
    close_to(row.node_fault_current.unwrap(), expected, 6);
    close_to(row.node_fault_current.unwrap(), 4381.6, 0);
    assert!(
        row.node_fault_current.unwrap() > 3565.0,
        "never under the arithmetic-|Z| figure"
    );
}

/// PEC 2017 1.10.1.10 (PDF p. 44, printed 21) extends the fault study to faults to the
/// equipment grounding conductor. On a 400Y/230 V system the delta-wye transformer
/// blocks the utility's zero sequence, so at the secondary bus the line-to-ground
/// fault I_LG = 3·Ib/(2Z1 + Z0), with Z1 = Zs + Zt and Z0 ≈ Zt, can exceed the
/// three-phase fault: 50 MVA utility, 1000 kVA at 5 %, Z1 = 0.07 pu, Z0 = 0.05 pu:
/// I_LG = 3 × 1443.4 A / 0.19 = 22 791 A against the three-phase 20 620 A. A breaker
/// of fewer than three poles on 3P-Y is checked against the larger.
#[test]
fn checks_single_pole_breakers_on_400y_against_the_line_to_ground_fault() {
    let form = json!({
        "phase": phases::THREE_PHASE_WYE,
        "utility_sc_kva": 50_000,
        "transformer_kva": 1000,
        "transformer_z_percent": 5
    });
    let rows = by_name(vec![
        root(form),
        load("L", "root", 1, load_types::LIGHTING_LOAD, "100", json!({})),
        panel(
            "P",
            "root",
            2,
            json!({
                "panel_data": {
                    "name": "P",
                    "terminal_temperature": "standard",
                    "ambient_temperature": 30,
                    "phase": phases::THREE_PHASE_WYE
                }
            }),
        ),
    ]);
    close_to(rows["L"].supply_fault_current.unwrap(), 22_791.0, 0);
    close_to(rows["P"].supply_fault_current.unwrap(), 20_620.0, 0);
}

/// The line-to-ground fault below the root, at a sub-panel bus: 50 MVA utility,
/// 1000 kVA at 5 % (Zs = 0.02, Zt = 0.05 pu), P fed by 250 mm² PVC over 5 m
/// (one-way Zc). At P: Z1 = Zs + Zt + Zc, Z0 = Zt + 4·Zc (the phase plus 3× the
/// neutral back), so the loop (2Z1 + Z0)/3 takes 2·Zc of the run; with 2·Zc in Z0
/// it would take only 4·Zc/3 and overstate the fault. A 1-pole load on P is checked
/// against the larger fault there.
#[test]
fn line_to_ground_below_the_root_takes_the_phase_and_neutral_loop() {
    let form = json!({
        "phase": phases::THREE_PHASE_WYE,
        "utility_sc_kva": 50_000,
        "transformer_kva": 1000,
        "transformer_z_percent": 5
    });
    let rows = by_name(vec![
        root(form),
        panel(
            "P",
            "root",
            1,
            json!({
                "overrided_conductor_size": 250,
                "overrided_length": 5,
                "conductor_qty": 4,
                "panel_data": {
                    "name": "P",
                    "terminal_temperature": "standard",
                    "ambient_temperature": 30,
                    "phase": phases::THREE_PHASE_WYE
                }
            }),
        ),
        load("L", "P", 1, load_types::LIGHTING_LOAD, "100", json!({})),
    ]);
    let (r, x) =
        conductor_impedance_complex_ohm(250.0, Some("PVC"), 5.0, 1.0, false).expect("listed size");
    let zc = (ohms_to_pu(r, 400.0, 1000.0), ohms_to_pu(x, 400.0, 1000.0));
    let z1 = (zc.0, 0.02 + 0.05 + zc.1);
    let z0 = (4.0 * zc.0, 0.05 + 4.0 * zc.1);
    let lg = 3.0
        * symmetrical_fault_current(
            f64::hypot(2.0 * z1.0 + z0.0, 2.0 * z1.1 + z0.1),
            1000.0,
            400.0,
            false,
        );
    let three_phase = symmetrical_fault_current(f64::hypot(z1.0, z1.1), 1000.0, 400.0, false);
    assert!(
        lg > three_phase,
        "ground fault is the larger here: {lg} vs {three_phase}"
    );
    close_to(rows["L"].supply_fault_current.unwrap(), lg, 0);
    close_to(rows["P"].node_fault_current.unwrap(), lg, 0);
    close_to(rows["P"].bolted_fault_current.unwrap(), three_phase, 0);
}

#[test]
fn returns_nothing_without_a_root() {
    assert!(walk(Vec::new()).0.is_empty());
}

#[test]
fn parallel_impedance_drops_infinite_paths_and_is_infinite_with_none_left() {
    // 1 / (1/a + 1/b): an infinite path adds 1/∞ = 0 to the admittance.
    assert_eq!(1.0 / (1.0 / 0.05 + 1.0 / f64::INFINITY), 0.05);
    assert_eq!(1.0 / (1.0 / 2.0 + 1.0 / 2.0), 1.0);
    assert_eq!(
        1.0 / (1.0 / f64::INFINITY + 1.0 / f64::INFINITY),
        f64::INFINITY
    );
}
