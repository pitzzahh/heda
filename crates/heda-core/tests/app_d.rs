//! PEC 2017 Appendix D Examples D1, D2, D3, D5, D6, D7, D8, D9 and D12 (PDF pp.
//! 1071-1080, printed 1045-1054) through the engine, with what heda models. Where the
//! PEC prints a value its own rules or arithmetic contradict, the test asserts heda's
//! value and names the erratum.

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
    // Branch circuits: the 2.10.1.11(C) dwelling circuits are 20 A on conductors that
    // carry the rating (3.5 mm² at 60 °C); the 10 A motor takes 250 % (25 A) on
    // conductors at 125 % of its full-load current (2.0 mm², 15 A).
    let ac = &feeder.rows["AC"];
    assert_eq!((ac.at, ac.conductor_size), (25.0, 2.0));
    for id in ["SA", "LA"] {
        let circuit = &feeder.rows[id];
        assert_eq!((circuit.at, circuit.conductor_size), (20.0, 3.5), "{id}");
    }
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
    // Branch circuits: the 8 kW range at 8000/230 = 34.8 A takes the next rating, 35 A,
    // on conductors carrying the rating (2.10.2.2(A)(3), 8.0 mm² at 60 °C); each 8 A motor
    // takes 250 % (20 A) on 125 % conductors (2.0 mm²).
    let computed = open(dwelling(false, true));
    let range = &computed.rows["R"];
    assert_eq!((range.at, range.conductor_size), (35.0, 8.0));
    for id in ["AC1", "AC2", "PU"] {
        let motor = &computed.rows[id];
        assert_eq!((motor.at, motor.conductor_size), (20.0, 2.0), "{id}");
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

/// D9 (PDF 1078, printed 1052): one 34 A three-phase motor branch circuit. D9 9.3 prints
/// a 100 A breaker; its own 250 % is 85 A, whose next standard rating is 90 A, and D10
/// (PDF 1079) takes "Largest ITD = 90 A" for the same motor: the 100 A is a book
/// erratum heda does not follow. Conductors at 125 % (42.5 A) at a 40 °C ambient:
/// 14 mm² (55 A at 60 °C × 0.91 = 50 A).
#[test]
fn app_d_d9_motor_branch_breaker_is_90_a_not_the_books_100_a() {
    let mut motor = load(
        "M",
        1.0,
        "three_phase_motor_rated_current",
        1.0,
        34.0,
        json!({}),
    );
    motor["load_data"]["ambient_temperature"] = json!(40);
    // A delta panel, as D9/D10 draw it.
    let mut nodes = vec![
        root("three_phase_delta", false, false),
        panel("three_phase_delta"),
    ];
    motor["parent_id"] = json!("P");
    nodes.push(motor);
    let computed = open(nodes);
    let m = &computed.rows["M"];
    assert_eq!((m.at, m.conductor_size), (90.0, 14.0));
}

/// D5 (PDF 1074-1075, printed 1048-1049): a 250 m² dwelling, 230 V single-phase
/// service. The book takes 2.20.3.23's 40 % on other loads (31 500 VA → 12 120 VA,
/// net 66 240 VA, 300 A on 2 × 325 mm², 400 A device); heda does not model that
/// demand (the larger load stands). Heda's feeder by its own rules: lighting
/// 6000 VA at 100 % (2.20.3.23, over 150 m²), small-appliance and laundry 3000 VA,
/// one 5000 VA dryer at 100 %, four 5000 VA water heaters at 75 % (2.20.3.14,
/// 15 000 VA), cooking by tally (17000 VA: Column C for four appliances, the
/// 1.5 kW microwave outside the table at 1500 VA), motors 33 620 VA, plus 25 % of
/// the largest (one 6000 VA package unit, 1500 VA): 82 620 VA, 359.2 A. The
/// 4.30.5.3 ceiling (390.5 A) holds no standard rating at or over the load, so the
/// main takes 400 A, D5's device; conductors on the load at 75 °C: 250 mm² (360 A),
/// where the book's 300 A load took two sets of 325 mm².
#[test]
fn app_d_d5_dwelling_over_150_m2_single_phase_service() {
    let motor = |id, circuit, amps, quantity| {
        load(
            id,
            circuit,
            "one_phase_motor_rated_current",
            quantity,
            amps,
            json!({}),
        )
    };
    let nodes = vec![
        root("one_phase", true, false),
        panel("one_phase"),
        load(
            "GL",
            1.0,
            "general_lighting",
            250.0,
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
        load(
            "OV",
            4.0,
            "lighting_load",
            2.0,
            4000.0,
            json!({ "appliance": "cooking" }),
        ),
        load(
            "RG",
            5.0,
            "lighting_load",
            1.0,
            8000.0,
            json!({ "appliance": "cooking" }),
        ),
        load(
            "MW",
            6.0,
            "lighting_load",
            1.0,
            1500.0,
            json!({ "appliance": "cooking" }),
        ),
        load(
            "RG12",
            7.0,
            "lighting_load",
            1.0,
            12_000.0,
            json!({ "appliance": "cooking" }),
        ),
        load(
            "DR",
            8.0,
            "convenience_outlet",
            1.0,
            5000.0,
            json!({ "appliance": "dryer" }),
        ),
        load(
            "WH",
            9.0,
            "lighting_load",
            4.0,
            5000.0,
            json!({ "appliance": "fixed" }),
        ),
        motor("ACU", 10.0, 6000.0 / 230.0, 2.0),
        motor("RAC", 11.0, 14.0, 6.0),
        motor("PU", 12.0, 10.0, 1.0),
    ];
    let computed = open(nodes);
    let p = &computed.rows["P"];
    assert!((p.feeder_load.unwrap() * 230.0 - 82_620.0).abs() < 1e-6);
    assert_eq!((p.at, p.conductor_size), (400.0, 250.0));
}

/// D7 (PDF 1076-1077, printed 1050-1051), one 90 m² dwelling unit of the twelve: the
/// book puts small-appliance and laundry inside Table 2.20.3.3's demand (5160 VA →
/// 3756 VA; net 11 996 VA, 54 A, 2 × 22 mm², 100 A device). Heda applies the table to
/// general lighting only (the permission it does not take): lighting 2160 VA (under
/// the first 3000 VA band), small-appliance and laundry 3000 VA, range 6400 VA,
/// motor 1840 VA + 25 % = 13 860 VA, 60.3 A. Breaker: the 78.3 A ceiling takes 70 A;
/// conductors on the load: 22 mm², the book's pair, at 60 °C.
#[test]
fn app_d_d7_one_dwelling_unit_of_twelve() {
    let computed = open(vec![
        root("one_phase", false, false),
        panel("one_phase"),
        load(
            "GL",
            1.0,
            "general_lighting",
            90.0,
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
        load(
            "R",
            4.0,
            "lighting_load",
            1.0,
            8000.0,
            json!({ "appliance": "cooking" }),
        ),
        load(
            "AC",
            5.0,
            "one_phase_motor_rated_current",
            1.0,
            8.0,
            json!({}),
        ),
    ]);
    let p = &computed.rows["P"];
    assert!((p.feeder_load.unwrap() * 230.0 - 13_860.0).abs() < 1e-6);
    assert_eq!((p.at, p.conductor_size), (70.0, 22.0));
}

/// D6 (PDF 1075-1076, printed 1049-1050): D5's dwelling on a 400Y/230 V three-phase
/// service, the package units three-phase. The book balances the load (98 A on their
/// 40 %-demand figures, 3 × 50 mm² + neutral, 125 A device). Heda's feeder VA is
/// D5's 83 535 VA (the room units' 25 % now falls a phase at a time); with the
/// single-phase loads spread by hand the heaviest phase (B, 29 602 VA adjusted)
/// draws 128.7 A against the balanced 120.6 A, so the main takes the next rating
/// over the load past its ceiling (150 A); the conductors take 50 mm² (140 A at
/// 75 °C), the book's size carrying heda's larger load.
#[test]
fn app_d_d6_dwelling_over_150_m2_three_phase_service() {
    let on = |node: Value, phase: &str| {
        let mut node = node;
        node["phase_assignment"] = json!(phase);
        node
    };
    let motor = |id, circuit, load_type, amps, quantity| {
        load(id, circuit, load_type, quantity, amps, json!({}))
    };
    let nodes = vec![
        root("three_phase_wye", true, false),
        panel("three_phase_wye"),
        on(
            load(
                "GL",
                1.0,
                "general_lighting",
                250.0,
                24.0,
                json!({ "occupancy": "dwelling" }),
            ),
            "B",
        ),
        on(
            load(
                "SA",
                2.0,
                "convenience_outlet",
                1.0,
                1500.0,
                json!({ "dwelling_circuit": "small_appliance" }),
            ),
            "A",
        ),
        on(
            load(
                "LA",
                3.0,
                "convenience_outlet",
                1.0,
                1500.0,
                json!({ "dwelling_circuit": "laundry" }),
            ),
            "C",
        ),
        on(
            load(
                "OV",
                4.0,
                "lighting_load",
                2.0,
                4000.0,
                json!({ "appliance": "cooking" }),
            ),
            "A",
        ),
        on(
            load(
                "RG",
                5.0,
                "lighting_load",
                1.0,
                8000.0,
                json!({ "appliance": "cooking" }),
            ),
            "B",
        ),
        on(
            load(
                "MW",
                6.0,
                "lighting_load",
                1.0,
                1500.0,
                json!({ "appliance": "cooking" }),
            ),
            "C",
        ),
        on(
            load(
                "RG12",
                7.0,
                "lighting_load",
                1.0,
                12_000.0,
                json!({ "appliance": "cooking" }),
            ),
            "C",
        ),
        on(
            load(
                "DR",
                8.0,
                "convenience_outlet",
                1.0,
                5000.0,
                json!({ "appliance": "dryer" }),
            ),
            "A",
        ),
        on(
            load(
                "WH1",
                9.0,
                "lighting_load",
                1.0,
                5000.0,
                json!({ "appliance": "fixed" }),
            ),
            "A",
        ),
        on(
            load(
                "WH2",
                10.0,
                "lighting_load",
                1.0,
                5000.0,
                json!({ "appliance": "fixed" }),
            ),
            "B",
        ),
        on(
            load(
                "WH3",
                11.0,
                "lighting_load",
                1.0,
                5000.0,
                json!({ "appliance": "fixed" }),
            ),
            "C",
        ),
        on(
            load(
                "WH4",
                12.0,
                "lighting_load",
                1.0,
                5000.0,
                json!({ "appliance": "fixed" }),
            ),
            "B",
        ),
        motor(
            "ACU",
            13.0,
            "three_phase_motor_rated_current",
            6000.0 / (400.0 * 1.732),
            2.0,
        ),
        on(
            motor("RAC1", 14.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "A",
        ),
        on(
            motor("RAC2", 15.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "A",
        ),
        on(
            motor("RAC3", 16.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "B",
        ),
        on(
            motor("RAC4", 17.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "B",
        ),
        on(
            motor("RAC5", 18.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "C",
        ),
        on(
            motor("RAC6", 19.0, "one_phase_motor_rated_current", 14.0, 1.0),
            "C",
        ),
        on(
            motor("PU", 20.0, "one_phase_motor_rated_current", 10.0, 1.0),
            "C",
        ),
    ];
    let computed = open(nodes);
    let p = &computed.rows["P"];
    assert!((p.feeder_load.unwrap() - 128.7).abs() < 0.05);
    assert_eq!((p.at, p.conductor_size), (150.0, 50.0));
}

/// D12 (PDF 1080, printed 1054): a 30 kVA regulator at 50 A full load on 14 mm² THW
/// (55 A at 60 °C) under a 60 A device. heda sizes its own breaker at the next rating
/// at or above the 50 A load (50 A, a standard rating) and reaches the same 14 mm²,
/// 55 A protecting 50 A either way.
#[test]
fn app_d_d12_regulator_branch() {
    let computed = open(vec![
        root("three_phase_wye", false, false),
        panel("three_phase_wye"),
        load(
            "REG",
            1.0,
            "three_phase_equipment",
            1.0,
            50.0 * 400.0 * 1.732,
            json!({}),
        ),
    ]);
    let reg = &computed.rows["REG"];
    assert_eq!(
        (reg.current, reg.at, reg.conductor_size),
        (50.0, 50.0, 14.0)
    );
}
