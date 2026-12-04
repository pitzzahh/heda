//! PEC 2017 Appendix D Examples D1, D2, D3 and D8 (PDF pp. 1071-1078, printed 1045-1052)
//! through the engine, with what heda models. Where the PEC prints a value its own rules
//! or arithmetic contradict, the test asserts heda's value and names the erratum.

use heda_core::session::Computed;
use heda_core::session::Session;
use heda_core::sizing::gec_size;
use serde_json::{json, Value};

fn root(phase: &str, is_service: bool, small_dwelling: bool) -> Value {
    json!({ "id": "root", "node_type": "root",
        "highest_unit_form": { "distribution_unit": "Utility Meter", "phase": phase,
            "is_service": is_service, "small_dwelling": small_dwelling } })
}

fn panel(phase: &str) -> Value {
    json!({
        "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": if phase == "one_phase" { 2 } else { 4 },
        "panel_data": { "name": "P", "phase": phase, "ambient_temperature": 30 }
    })
}

/// A noncontinuous load on panel "P", `extra` merged into its `load_data`.
fn load(
    id: &str,
    circuit: f64,
    load_type: &str,
    quantity: f64,
    varies: f64,
    extra: Value,
) -> Value {
    let mut load = json!({
        "id": id, "node_type": "load", "parent_id": "P", "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": load_type, "quantity": quantity, "varies": varies,
            "continuous": false }
    });
    for (key, value) in extra.as_object().unwrap() {
        load["load_data"][key] = value.clone();
    }
    load
}

fn open(nodes: Vec<Value>) -> Computed {
    Session::default().open(json!({}), nodes).unwrap()
}

/// D1: 50 m², a 1200 W iron, an 80 VA TV, a 75 VA fan and a 20 VA radio on the one
/// 2.10.1.11(C)(5) circuit: 50 × 24 + 1200 + 80 + 75 + 20 = 2575 VA, 2575 / 230 = 11.2 A
/// (1.1), one 20 A circuit (1.2), 3.5 mm² service conductors (1.3), a 20 A breaker (1.4)
/// and an 8.0 mm² grounding electrode conductor (1.5, Table 2.50.3.17). PDF 1071-1072
/// (printed 1045-1046).
#[test]
fn app_d_d1_small_dwelling_on_one_20_a_circuit() {
    let computed = open(vec![
        root("one_phase", true, true),
        panel("one_phase"),
        load("L", 1.0, "lighting_load", 1.0, 2575.0, json!({})),
    ]);
    let circuit = &computed.rows["L"];
    assert_eq!((circuit.va, circuit.current), (2575.0, 11.2));
    assert_eq!((circuit.at, circuit.conductor_size), (20.0, 3.5));
    let service = &computed.rows["P"];
    assert_eq!((service.at, service.conductor_size), (20.0, 3.5));
    assert_eq!(gec_size(service.conductor_size), Some(8.0));
}

/// D2's dwelling (PDF 1072, printed 1046): 145 m² × 24 = 3480 VA general lighting, a
/// 1500 VA small-appliance and a 1500 VA laundry circuit, a 1.5 hp room air conditioner at
/// 10 A; D3 (PDF 1073-1074, printed 1047-1048) adds an 8 kW range, two 1 hp air
/// conditioners and a 1 hp pump at 8 A each.
fn dwelling(is_service: bool, d3: bool) -> Vec<Value> {
    let motor = |id, circuit, amps| {
        load(
            id,
            circuit,
            "one_phase_motor_rated_current",
            1.0,
            amps,
            json!({}),
        )
    };
    let mut nodes = vec![
        root("one_phase", is_service, false),
        panel("one_phase"),
        load(
            "GL",
            1.0,
            "general_lighting",
            145.0,
            24.0,
            json!({ "occupancy": "dwelling" }),
        ),
        load(
            "SA",
            2.0,
            "convenience_outlet",
            1.0,
            1500.0,
            json!({ "dwelling_circuit": "small_appliance" }),
        ),
        load(
            "LA",
            3.0,
            "convenience_outlet",
            1.0,
            1500.0,
            json!({ "dwelling_circuit": "laundry" }),
        ),
        motor("AC", 4.0, 10.0),
    ];
    if d3 {
        nodes.extend([
            load(
                "R",
                5.0,
                "lighting_load",
                1.0,
                8000.0,
                json!({ "appliance": "cooking" }),
            ),
            motor("AC1", 6.0, 8.0),
            motor("AC2", 7.0, 8.0),
            motor("PU", 8.0, 8.0),
        ]);
    }
    nodes
}

/// D2 (PDF 1072, printed 1046). The PEC takes Table 2.20.3.3 on the lighting plus the
/// small-appliance and laundry loads (2.20.3.13 "shall be permitted"): 3000 plus
/// 3480 × 35 % plus 2300 = 6518 VA, 31 A with 25 % of the motor. heda applies the table to general
/// lighting only (the permission it does not take, the larger load): 3000 + 480 × 35 % =
/// 3168, + 1500 + 1500 + 2300 + 25 % × 2300 = 9043 VA, 39.32 A.
///
/// Breaker: as a feeder, heda's 4.30.5.3 ceiling (9043 − 2875 + 25 A × 230) / 230 =
/// 51.8 A takes 50 A, D2's "50 A 1-pole 240 V MCCB" (2.4(B)), on 8 mm² (40 A at 60 °C,
/// 2.40.1.4(B)). As the service it is 60 A on 22 mm²: 2.30.6.10 sets 60 A for more than
/// two 2-wire circuits and 2.30.4.3(B) the conductor at the disconnect's rating. D2's own
/// 50 A breaker on 14 mm² TW (55 A) is below both: a PEC erratum heda does not follow.
#[test]
fn app_d_d2_dwelling_up_to_150_m2() {
    let feeder = open(dwelling(false, false));
    let p = &feeder.rows["P"];
    assert!((p.feeder_load.unwrap() * 230.0 - 9043.0).abs() < 1e-6);
    assert_eq!((p.at, p.conductor_size), (50.0, 8.0));
    let service = open(dwelling(true, false));
    let p = &service.rows["P"];
    assert_eq!((p.at, p.conductor_size), (60.0, 22.0));
}

/// D3 (PDF 1073-1074, printed 1047-1048). The range is Table 2.20.3.16 Column B, one at
/// 80 % = 6400 VA, as D3 3.1. heda's feeder: 3168 + 1500 + 1500 (D2's divergence) + 6400 +
/// 2300 + 3 × 1840 + 25 % × 2300 = 20 963 VA, 91.14 A (D3: 18 438 VA, 83 A). Breaker:
/// the ceiling (20 963 − 2875 + 25 A × 230) / 230 = 103.6 A takes 100 A (4.30.5.3, the
/// largest standard rating not over it); D3's 125 A exceeds its own 95 A ITD figure
/// (3.4(A)(2)), a PEC erratum heda does not follow. Conductor 38 mm², D3's two 38 mm²
/// THW; grounding electrode conductor 14 mm² (Table 2.50.3.17), D3's diagram.
#[test]
fn app_d_d3_dwelling_with_a_range_and_four_motors() {
    for is_service in [false, true] {
        let computed = open(dwelling(is_service, true));
        let p = &computed.rows["P"];
        assert!((p.feeder_load.unwrap() * 230.0 - 20_963.0).abs() < 1e-6);
        assert_eq!(
            (p.at, p.conductor_size),
            (100.0, 38.0),
            "service {is_service}"
        );
        assert_eq!(gec_size(p.conductor_size), Some(14.0));
    }
}

/// D8 (PDF 1077-1078, printed 1051-1052): 600 000 VA × 0.28 (Table 2.20.4.5, which heda
/// does not model) = 168 000 VA on 400Y/230 V, entered here balanced, 56 000 VA a phase.
/// D8 8.6: 168 000 / (400 × 1.732) = 242 A; heda sizes on the phase, 56 000 / 230 =
/// 243.48 A (3 × 230 V is 690 V, not 692.8 V). 8.7(B): a 250 A 3-pole MCCB, heda's too.
/// D8's 200 mm² THW is for its 300 A fuse option; on the 250 A breaker heda takes
/// 125 mm² (255 A at 75 °C, Table 3.10.2.6(B)(16)).
#[test]
fn app_d_d8_multifamily_service_on_400y_230_v() {
    let phase_load = |id: &str, circuit: f64| {
        let mut node = load(id, circuit, "lighting_load", 1.0, 56_000.0, json!({}));
        node["phase_assignment"] = json!(id);
        node
    };
    let computed = open(vec![
        root("three_phase_wye", false, false),
        panel("three_phase_wye"),
        phase_load("A", 1.0),
        phase_load("B", 2.0),
        phase_load("C", 3.0),
    ]);
    let p = &computed.rows["P"];
    assert!((p.feeder_load.unwrap() - 56_000.0 / 230.0).abs() < 1e-9);
    assert_eq!((p.at, p.conductor_size), (250.0, 125.0));
}
