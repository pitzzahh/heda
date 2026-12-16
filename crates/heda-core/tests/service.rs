//! PEC 2017 2.30.6.10 and 2.30.6.11: the minimum rating of the service disconnecting
//! means, checked against the rendered page (Article 2.30, p. 79).

use heda_core::session::Session;
use serde_json::{json, Value};

fn root(is_service: Option<bool>) -> Value {
    let mut form = json!({ "distribution_unit": "Utility Meter", "phase": "one_phase" });
    if let Some(is_service) = is_service {
        form["is_service"] = json!(is_service);
    }
    json!({ "id": "root", "node_type": "root", "highest_unit_form": form })
}

fn panel(id: &str, circuit: f64) -> Value {
    json!({
        "id": id, "node_type": "panel", "parent_id": "root", "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": 2,
        "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30 }
    })
}

fn load(id: &str, parent: &str, circuit: f64, qty: f64) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": qty,
        "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 400 }
    })
}

fn main_at(nodes: Vec<Value>, id: &str) -> f64 {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap().rows[id].at
}

#[test]
fn more_than_two_circuits_need_a_60_a_service_disconnect() {
    // (D)/(E): 3 × 400 VA lighting is 5.2 A, but the service main is at least 60 A.
    let nodes = vec![
        root(None),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
        load("b", "SP", 2.0, 2.0),
        load("c", "SP", 3.0, 2.0),
    ];
    assert_eq!(main_at(nodes, "SP"), 60.0);
}

#[test]
fn two_2_wire_circuits_need_30_a() {
    // (C): not more than two 2-wire branch circuits.
    let nodes = vec![
        root(None),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
        load("b", "SP", 2.0, 2.0),
    ];
    assert_eq!(main_at(nodes, "SP"), 30.0);
    // A 3-wire circuit is not a 2-wire one, so (E) applies.
    let nodes = vec![
        root(None),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
        load("b", "SP", 2.0, 3.0),
    ];
    assert_eq!(main_at(nodes, "SP"), 60.0);
}

#[test]
fn a_one_circuit_installation_needs_15_a() {
    // (A): only the limited loads of a single branch circuit, 2- or 3-wire; 400 VA is
    // 1.7 A, so the 15 A minimum is the main. An empty service panel has no more.
    let nodes = vec![root(None), panel("SP", 1.0), load("a", "SP", 1.0, 3.0)];
    assert_eq!(main_at(nodes, "SP"), 15.0);
    assert_eq!(main_at(vec![root(None), panel("SP", 1.0)], "SP"), 15.0);
}

#[test]
fn a_one_circuit_dwelling_needs_20_a() {
    // (B): a dwelling unit on the single branch circuit 2.10.1.11(C)(5) permits to one of
    // at most 50 m² (and 3680 VA, one 20 A 2-wire circuit).
    let mut dwelling = root(None);
    dwelling["highest_unit_form"]["small_dwelling"] = json!(true);
    let nodes = vec![
        dwelling.clone(),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
    ];
    assert_eq!(main_at(nodes, "SP"), 20.0);
    // A second circuit takes it out of (B): (C) for two 2-wire circuits.
    let nodes = vec![
        dwelling,
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
        load("b", "SP", 2.0, 2.0),
    ];
    assert_eq!(main_at(nodes, "SP"), 30.0);
}

/// Loads outside the service's tree: two whose parent is missing (a tampered or broken
/// file), or two under a second root.
fn strays() -> [Vec<Value>; 2] {
    [
        vec![
            load("x", "missing", 1.0, 2.0),
            load("y", "missing", 2.0, 2.0),
        ],
        vec![
            json!({ "id": "r2", "node_type": "root" }),
            load("x", "r2", 1.0, 2.0),
            load("y", "r2", 2.0, 2.0),
        ],
    ]
}

#[test]
fn loads_outside_the_service_tree_do_not_count_toward_its_minimum() {
    // (A): the service still feeds one branch circuit, so 15 A, not (E)'s 60 A.
    for stray in strays() {
        let mut nodes = vec![root(None), panel("SP", 1.0), load("a", "SP", 1.0, 3.0)];
        nodes.extend(stray);
        assert_eq!(main_at(nodes, "SP"), 15.0);
    }
}

#[test]
fn loads_outside_the_tree_leave_a_small_dwelling_on_its_single_circuit() {
    // (B) and 2.10.1.11(C)(5): the dwelling's one circuit stays its single circuit.
    let mut dwelling = root(None);
    dwelling["highest_unit_form"]["small_dwelling"] = json!(true);
    let base = vec![dwelling, panel("SP", 1.0), load("a", "SP", 1.0, 2.0)];
    let mut session = Session::default();
    let alone = session.open(json!({}), base.clone()).unwrap().rows;
    for stray in strays() {
        let mut nodes = base.clone();
        nodes.extend(stray);
        let rows = session.open(json!({}), nodes).unwrap().rows;
        assert_eq!(rows["SP"].at, 20.0);
        assert_eq!(rows["SP"], alone["SP"]);
        assert_eq!(rows["a"], alone["a"]);
    }
}

#[test]
fn a_supply_that_is_not_the_service_keeps_the_feeder_rating() {
    let nodes = vec![
        root(Some(false)),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
        load("b", "SP", 2.0, 2.0),
        load("c", "SP", 3.0, 2.0),
    ];
    // 3 × 400 VA continuous lighting is 6.52 A at 125 % (2.15.1.3): the smallest rating.
    assert_eq!(main_at(nodes, "SP"), 15.0);
}

#[test]
fn the_disconnects_on_the_service_count_together() {
    // 2.30.6.11: three 2-wire circuits need 60 A combined ((D)/(E)); P2's own 15 A main
    // leaves 45 A for P1, the first panel.
    let nodes = vec![
        root(None),
        panel("P1", 1.0),
        panel("P2", 2.0),
        load("a", "P1", 1.0, 2.0),
        load("b", "P1", 2.0, 2.0),
        load("c", "P2", 1.0, 2.0),
    ];
    assert_eq!(main_at(nodes.clone(), "P1"), 45.0);
    assert_eq!(main_at(nodes, "P2"), 15.0);
    // A 15 A lighting circuit on the service leaves 45 A for the panel, itself a
    // standard rating (Table 2.40.1.6(A)).
    let nodes = vec![
        root(None),
        panel("P1", 1.0),
        load("d", "root", 2.0, 2.0),
        load("a", "P1", 1.0, 2.0),
        load("b", "P1", 2.0, 2.0),
    ];
    assert_eq!(main_at(nodes, "P1"), 45.0);
}

#[test]
fn a_write_to_a_sibling_on_the_service_updates_the_service_main() {
    let mut session = Session::default();
    let all = session
        .open(
            json!({}),
            vec![
                root(None),
                panel("P1", 1.0),
                load("L", "root", 2.0, 2.0),
                load("a", "P1", 1.0, 2.0),
            ],
        )
        .unwrap();
    // Two 2-wire circuits: (C), 30 A, met by L's 15 A and P1's own 15 A.
    assert_eq!(all.rows["P1"].at, 15.0);
    // L becomes 3-wire, so (E) asks 60 A; L's 15 A leaves 45 A for P1. Only L was written.
    let changed = session.put(vec![load("L", "root", 2.0, 3.0)]).unwrap();
    assert_eq!(changed.rows["P1"].at, 45.0);
}

#[test]
fn a_third_circuit_raises_the_service_main() {
    let mut session = Session::default();
    let all = session
        .open(
            json!({}),
            vec![
                root(None),
                panel("SP", 1.0),
                load("a", "SP", 1.0, 2.0),
                load("b", "SP", 2.0, 2.0),
            ],
        )
        .unwrap();
    assert_eq!(all.rows["SP"].at, 30.0);
    let changed = session.put(vec![load("c", "SP", 3.0, 2.0)]).unwrap();
    assert_eq!(changed.rows["SP"].at, 60.0);
    // The conductor follows the main: a panel main sizes on its breaker rating.
    assert!(changed.rows["SP"].conductor_size > all.rows["SP"].conductor_size);
    let changed = session.remove(&["c".to_owned()]);
    assert_eq!(changed.rows["SP"].at, 30.0);
}

fn motor(id: &str, parent: &str, circuit: f64, flc: f64) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": "one_phase_motor_rated_current", "quantity": 1,
            "varies": flc, "continuous": true }
    })
}

#[test]
fn a_service_main_raised_to_its_minimum_keeps_its_conductor_at_that_rating() {
    // An 8 A motor and two 400 VA lighting circuits: the 4.30.2.4 load is about 13 A, but
    // 2.30.6.10(E) makes the service main 60 A. heda holds the service conductors at that
    // (E) minimum as 2.30.4.3(B) holds (A)–(D) (2.30.7.1(A) Ex. No. 2 would let 14 mm²
    // sit under it). At 60 A (≤ 100 A, 1.10.1.15(C)(1)(a)) the 60 °C column of
    // Table 3.10.2.6(B)(16) applies: 14 mm² is 55 A, 22 mm² is 70 A.
    let mut session = Session::default();
    let all = session
        .open(
            json!({}),
            vec![
                root(None),
                panel("SP", 1.0),
                motor("m", "SP", 1.0, 8.0),
                load("a", "SP", 2.0, 2.0),
                load("b", "SP", 3.0, 2.0),
            ],
        )
        .unwrap();
    assert_eq!(all.rows["SP"].at, 60.0);
    assert_eq!(all.rows["SP"].conductor_size, 22.0);
}

#[test]
fn the_service_conductors_carry_the_minimum_rating_whatever_the_motor_breaker() {
    // PEC 2017 2.30.4.3(B): the ungrounded service-entrance conductors have an ampacity
    // not less than the 2.30.6.10(A)–(D) minimum. (C), a motor and one lighting circuit
    // (two 2-wire circuits), is 30 A, even once the motor's own 250 % breaker
    // (Table 4.30.4.2) reaches 30 A by itself.
    for flc in [10.0, 12.0, 16.0] {
        let mut session = Session::default();
        let rows = session
            .open(
                json!({}),
                vec![
                    root(None),
                    panel("SP", 1.0),
                    motor("m", "SP", 1.0, flc),
                    load("a", "SP", 2.0, 2.0),
                ],
            )
            .unwrap()
            .rows;
        let ampacity = rows["SP"].ampacity.unwrap();
        assert!(ampacity >= 30.0, "FLC {flc} A: {ampacity} A");
    }
    // heda holds the (E) 60 A minimum the same way (three circuits).
    for flc in [20.0, 22.0, 24.0, 28.0] {
        let mut session = Session::default();
        let rows = session
            .open(
                json!({}),
                vec![
                    root(None),
                    panel("SP", 1.0),
                    motor("m", "SP", 1.0, flc),
                    load("a", "SP", 2.0, 2.0),
                    load("b", "SP", 3.0, 2.0),
                ],
            )
            .unwrap()
            .rows;
        let ampacity = rows["SP"].ampacity.unwrap();
        assert!(ampacity >= 60.0, "FLC {flc} A: {ampacity} A");
    }
}

/// An edit's answer for every panel on the supply, against the same documents opened fresh.
fn answers_match_a_fresh_open(nodes: Vec<Value>, write: Value) {
    let mut session = Session::default();
    session.open(json!({}), nodes.clone()).unwrap();
    let answered = session.put(vec![write.clone()]).unwrap().rows;
    let mut written = nodes;
    written.retain(|node| node["id"] != write["id"]);
    written.push(write);
    let fresh = Session::default().open(json!({}), written).unwrap().rows;
    for id in ["A", "B"] {
        let row = answered
            .get(id)
            .unwrap_or_else(|| panic!("{id} was not recomputed"));
        assert_eq!(row.at, fresh[id].at, "{id}");
        assert_eq!(row.conductor_size, fresh[id].conductor_size, "{id}");
    }
}

#[test]
fn a_panel_moved_ahead_of_the_service_disconnect_takes_over_its_minimum() {
    // 2.30.6.10(E) and 2.30.6.11: three 2-wire circuits need 60 A combined. The first
    // panel on the supply makes up what the others lack (A 45 A, B 15 A); renumbering
    // B ahead of A swaps the two, and both answer it at once.
    let nodes = vec![
        root(None),
        panel("A", 2.0),
        load("a1", "A", 1.0, 2.0),
        load("a2", "A", 2.0, 2.0),
        load("a3", "A", 3.0, 2.0),
        panel("B", 3.0),
    ];
    answers_match_a_fresh_open(nodes.clone(), panel("B", 1.0));
    answers_match_a_fresh_open(nodes, panel("A", 4.0));
}

fn supply_lines(nodes: Vec<Value>) -> Vec<String> {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap();
    session.riser("root").unwrap().boxes[0].lines.clone()
}

fn panels(count: u32) -> Vec<Value> {
    (1..=count)
        .map(|n| panel(&format!("P{n}"), n.into()))
        .collect()
}

#[test]
fn a_service_has_at_most_six_disconnects_2_30_6_2_a() {
    // "Not more than six switches or sets of circuit breakers" per service.
    let six = [vec![root(None)], panels(6)].concat();
    assert!(!supply_lines(six)
        .iter()
        .any(|l| l.starts_with("Service disconnects")));
    let seven = [
        vec![root(None)],
        panels(6),
        vec![load("a", "root", 7.0, 2.0)],
    ]
    .concat();
    assert!(supply_lines(seven.clone()).contains(&"Service disconnects: 7, over 6".to_string()));
    // A building supplied by a feeder has no service disconnects.
    let mut feeder = seven;
    feeder[0] = root(Some(false));
    assert!(!supply_lines(feeder)
        .iter()
        .any(|l| l.starts_with("Service disconnects")));
}

#[test]
fn a_transformer_secondary_takes_at_most_six_devices_table_4_50_1_3_b_note_2() {
    // 150 kVA at 230 V: 652.2 A × 125 % = 815.2 A, 800 A at most. Seven 15 A mains add up
    // to 105 A, within it, but Note 2 permits no more than six circuit breakers.
    let mut source = root(None);
    source["highest_unit_form"]["transformer_kva"] = json!(150);
    let lines = supply_lines([vec![source.clone()], panels(6)].concat());
    assert!(
        lines.contains(&"Secondary OCPD ≤ 800 A".to_string()),
        "{lines:?}"
    );
    let lines = supply_lines([vec![source], panels(7)].concat());
    assert!(
        lines.contains(&"Secondary OCPD ≤ 800 A, OVER".to_string()),
        "{lines:?}"
    );
}

/// PEC 2017 2.10.1.11(C)(5) (PDF p.65): a dwelling unit of at most 50 m² may have a single
/// 20-ampere 2-wire branch circuit, its total load not over 3680 VA. heda sizes that circuit
/// at 20 A, on the 3.5 mm² copper 2.40.1.4(D)(5) protects at 20 A, and flags only the load.
#[test]
fn a_small_dwellings_single_circuit_is_20_a_up_to_3680_va_2_10_1_11_c_5() {
    let mut dwelling = root(None);
    dwelling["highest_unit_form"]["small_dwelling"] = json!(true);
    let circuit = |va: f64| {
        json!({ "id": "a", "node_type": "load", "parent_id": "SP", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2, "conductor_insulation": "THHN-Cu",
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": va } })
    };
    let nodes = |va: f64| vec![dwelling.clone(), panel("SP", 1.0), circuit(va)];
    // 400 VA is 1.7 A, a 15 A circuit anywhere else; here it is the 20 A one.
    let mut session = Session::default();
    let row = session.open(json!({}), nodes(400.0)).unwrap().rows["a"].clone();
    assert_eq!((row.at, row.conductor_size), (20.0, 3.5));
    assert!(!supply_lines(nodes(400.0))
        .iter()
        .any(|l| l.starts_with("Single circuit")));
    // 3680 VA is the limit itself ("shall not exceed").
    assert!(!supply_lines(nodes(3680.0))
        .iter()
        .any(|l| l.starts_with("Single circuit")));
    assert!(supply_lines(nodes(3700.0)).contains(&"Single circuit: 3700 VA, over 3680".to_string()));
    // Not a small dwelling: the same circuit is 15 A on 2.0 mm².
    let mut session = Session::default();
    let nodes = vec![root(None), panel("SP", 1.0), circuit(400.0)];
    let row = session.open(json!({}), nodes).unwrap().rows["a"].clone();
    assert_eq!((row.at, row.conductor_size), (15.0, 2.0));
}

/// The 2.10.1.11(C)(5) circuit follows the project: a second circuit or clearing
/// `small_dwelling` takes it back to its own 15 A, and the circuit left alone is 20 A again.
#[test]
fn the_single_dwelling_circuit_follows_later_edits() {
    let mut dwelling = root(None);
    dwelling["highest_unit_form"]["small_dwelling"] = json!(true);
    let mut session = Session::default();
    let nodes = vec![
        dwelling.clone(),
        panel("SP", 1.0),
        load("a", "SP", 1.0, 2.0),
    ];
    assert_eq!(session.open(json!({}), nodes).unwrap().rows["a"].at, 20.0);
    let at = |session: &mut Session| session.snapshot().computed.rows["a"].at;
    session.put(vec![load("b", "SP", 2.0, 2.0)]).unwrap();
    assert_eq!(at(&mut session), 15.0);
    session.remove(&["b".into()]);
    assert_eq!(at(&mut session), 20.0);
    dwelling["highest_unit_form"]["small_dwelling"] = json!(false);
    session.put(vec![dwelling]).unwrap();
    assert_eq!(at(&mut session), 15.0);
}

/// 2.30.6.10 (PDF 102, printed 79): "In no case shall the rating be lower than" (A)-(E);
/// 2.30.6.11: the combined ratings of all the service disconnects count. Three 15 A
/// circuits wired straight on the service, with no panel to raise, are 45 A of the 60 A
/// (E) requires; two 2-wire ones are the 30 A (C) requires.
#[test]
fn circuits_straight_on_the_service_meet_its_minimum_2_30_6_10() {
    let under = |line: &String| line.contains("under");
    let three = vec![
        root(None),
        load("a", "root", 1.0, 2.0),
        load("b", "root", 2.0, 2.0),
        load("c", "root", 3.0, 2.0),
    ];
    // The box wraps its lines, so read them as one text.
    assert!(supply_lines(three.clone())
        .join(" ")
        .contains("Service disconnects: 45 A, under 60 A"));
    let two = vec![
        root(None),
        load("a", "root", 1.0, 2.0),
        load("b", "root", 2.0, 2.0),
    ];
    assert!(!supply_lines(two).iter().any(under));
    // A building supplied by a feeder has no service minimum.
    let mut feeder = three;
    feeder[0] = root(Some(false));
    assert!(!supply_lines(feeder).iter().any(under));
    // A panel on the service is raised to make up the rest, so nothing is short.
    let panel_on_service = vec![
        root(None),
        panel("P", 1.0),
        load("a", "P", 1.0, 2.0),
        load("b", "P", 2.0, 2.0),
        load("c", "P", 3.0, 2.0),
    ];
    assert!(!supply_lines(panel_on_service).iter().any(under));
}
