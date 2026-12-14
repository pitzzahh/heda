//! Grounding and bonding at the supply, PEC 2017 Article 2.50 (#294).
//! Table values read on the rendered pages: Table 2.50.3.17 (PDF p. 136) and Table
//! 2.50.5.13(C)(1) with its notes (PDF p. 140). heda's conductors are all copper.

use heda_core::session::Session;
use heda_core::sizing::{bonding_jumper_size, gec_size, Egc};
use serde_json::{json, Value};

#[test]
fn gec_pec_2017_table_2_50_3_17_copper() {
    for (area, gec) in [
        (30.0, 8.0),
        (38.0, 14.0),
        (50.0, 14.0),
        (60.0, 22.0),
        (80.0, 22.0),
        (100.0, 30.0),
        (175.0, 30.0),
        (200.0, 50.0),
        (325.0, 50.0),
        (375.0, 60.0),
        (500.0, 60.0),
        (750.0, 80.0),
    ] {
        assert_eq!(gec_size(area), Some(gec), "{area} mm²");
    }
    assert_eq!(gec_size(0.0), None);
}

#[test]
fn bonding_jumper_pec_2017_table_2_50_5_13_c_1_copper() {
    for (area, jumper) in [
        (30.0, 8.0),
        (50.0, 14.0),
        (80.0, 22.0),
        (175.0, 30.0),
        (325.0, 50.0),
        (500.0, 60.0),
    ] {
        assert_eq!(bonding_jumper_size(area), Some(jumper), "{area} mm²");
    }
    // Note 1: over 500 mm², 12½ % of the area. 3 × 250 = 750 mm² → 93.75 mm², so 100 mm².
    assert_eq!(bonding_jumper_size(750.0), Some(100.0));
    // 4 × 500 = 2000 mm² → 250 mm² exactly.
    assert_eq!(bonding_jumper_size(2000.0), Some(250.0));
    // Past 4000 mm², 12½ % is past the largest Table 3.10.2.6(B)(16) size (500 mm²):
    // Note 1 still asks 12½ % of the area, never the whole area. 4500 → 562.5 mm²
    // (e.g. nine 500 mm² sets in parallel); 8000 → 1000 mm².
    assert_eq!(bonding_jumper_size(4500.0), Some(562.5));
    assert_eq!(bonding_jumper_size(8000.0), Some(1000.0));
    assert_eq!(bonding_jumper_size(-1.0), None);
}

fn panel(id: &str, sets: f64, size: f64) -> Value {
    json!({
        "id": id, "node_type": "panel", "parent_id": "root", "circuit_number": 1,
        "conductor_sets": sets, "conductor_qty": 2, "pole": "2", "length": 10,
        "overrided_conductor_size": size,
        "conductor_insulation": "THHN-Cu", "egc_insulation": "TW-Cu", "conduit_type": "PVC",
        "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30 }
    })
}

fn supply_lines(form: Value, panels: Vec<Value>) -> Vec<String> {
    let mut session = Session::default();
    let mut nodes = vec![json!({ "id": "root", "node_type": "root", "highest_unit_form": form })];
    nodes.extend(panels);
    session.open(json!({}), nodes).unwrap();
    let layout = session.riser("root").unwrap();
    layout.boxes[0].lines.clone()
}

#[test]
fn the_service_shows_its_gec_and_main_bonding_jumper() {
    // One set of 38 mm²: Table 2.50.3.17 and Table 2.50.5.13(C)(1) both give 14 mm².
    let lines = supply_lines(
        json!({ "phase": "one_phase" }),
        vec![panel("MDP", 1.0, 38.0)],
    );
    assert_eq!(
        lines[1..3],
        ["GEC ≥ 14 mm² Cu", "Main bonding jumper ≥ 14 mm² Cu"]
    );
}

#[test]
fn parallel_sets_count_by_their_equivalent_area() {
    // 3 sets × 250 mm² = 750 mm²: GEC 80 mm²; jumper 12½ % → 100 mm² (Note 1).
    let lines = supply_lines(
        json!({ "phase": "one_phase" }),
        vec![panel("MDP", 3.0, 250.0)],
    );
    assert_eq!(
        lines[1..3],
        ["GEC ≥ 80 mm² Cu", "Main bonding jumper ≥ 100 mm² Cu"]
    );
}

#[test]
fn the_sets_of_each_service_disconnect_add_up_note_3_for_the_gec() {
    // Two service panels of 100 mm² each: 200 mm² → GEC 50 mm² (Table 2.50.3.17).
    // 2.50.2.9(D)(2): the main bonding jumper of each enclosure is sized on the largest
    // ungrounded service conductor serving it, 100 mm² → 30 mm² (Table 2.50.5.13(C)(1)).
    let lines = supply_lines(
        json!({ "phase": "one_phase" }),
        vec![panel("MDP-1", 1.0, 100.0), panel("MDP-2", 1.0, 100.0)],
    );
    assert_eq!(
        lines[1..5],
        [
            "GEC ≥ 50 mm² Cu",
            "Main bonding jumpers:",
            "MDP-1 ≥ 30 mm² Cu",
            "MDP-2 ≥ 30 mm² Cu"
        ]
    );
}

#[test]
fn a_service_transformer_still_takes_a_main_bonding_jumper_2_50_2_9_d_1() {
    // The utility's transformer supplies a service (2.50.2.5), not a separately derived
    // system (2.50.2.11): 60 mm² → GEC 22 mm², main bonding jumper 22 mm².
    let lines = supply_lines(
        json!({ "phase": "one_phase", "transformer_kva": 50 }),
        vec![panel("MDP", 1.0, 60.0)],
    );
    assert!(lines.contains(&"GEC ≥ 22 mm² Cu".to_string()), "{lines:?}");
    assert!(lines.contains(&"Main bonding jumper ≥ 22 mm² Cu".to_string()));
    assert!(!lines.iter().any(|line| line.starts_with("System")));
}

#[test]
fn a_feeder_supplied_building_has_no_main_bonding_jumper_2_50_2_13_b_1() {
    // Its grounded conductor is not connected to the EGC or the electrode; it still has a
    // GEC (2.50.2.13(E), Table 2.50.3.17): 38 mm² → 14 mm².
    let lines = supply_lines(
        json!({ "phase": "one_phase", "is_service": false }),
        vec![panel("MDP", 1.0, 38.0)],
    );
    assert_eq!(lines[1..], ["GEC ≥ 14 mm² Cu"]);
}

#[test]
fn an_upsized_feeder_grows_its_egc_pec_2017_2_50_6_13_b() {
    let mut session = Session::default();
    let mut lp = panel("LP", 1.0, 0.0);
    lp.as_object_mut()
        .unwrap()
        .remove("overrided_conductor_size");
    let load = |id: &str, size: Option<f64>, egc: Option<f64>| {
        let mut node = json!({
            "id": id, "node_type": "load", "parent_id": "LP", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2, "length": 10,
            "overrided_at": 60,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 400 }
        });
        if let Some(size) = size {
            node["overrided_conductor_size"] = json!(size);
        }
        if let Some(egc) = egc {
            node["overrided_egc_size"] = json!(egc);
        }
        node
    };
    session
        .open(
            json!({}),
            vec![
                json!({ "id": "root", "node_type": "root",
                        "highest_unit_form": { "phase": "one_phase" } }),
                lp,
                load("plain", None, None),
                load("upsized", Some(80.0), None),
                load("set", Some(80.0), Some(5.5)),
            ],
        )
        .unwrap();
    let rows = session.snapshot().computed.rows;
    // 60 AT: Table 2.50.6.13 gives 5.5 mm². The 60 A breaker protects the conductor
    // (2.40.1.4): at 60 °C terminations (1.10.1.15(C)) 14 mm² carries 55 A, and (B) allows
    // 60 A as the next standard rating above it.
    assert_eq!(rows["plain"].egc_size, Egc::Size(5.5));
    assert_eq!(rows["plain"].conductor_size, 14.0);
    // Upsized to 80 mm²: 5.5 × 80 / 14 = 31.4 mm², so the next standard size, 38 mm².
    assert_eq!(rows["upsized"].egc_size, Egc::Size(38.0));
    // The engineer's EGC stands.
    assert_eq!(rows["set"].egc_size, Egc::Size(5.5));
}

fn on_line(mut panel: Value, line: &str) -> Value {
    panel["phase_assignment"] = json!(line);
    panel
}

#[test]
fn single_phase_sets_add_up_per_line_note_3() {
    // Note 3 takes the largest sum of the corresponding conductors of each set, so on a
    // three-phase supply only the sets on the same line add. 3P-Y, one 30 mm² set on each
    // of A, B and C: 30 mm² per line, GEC 8 mm² and jumper 8 mm² (not 90 mm²'s 30 mm²).
    let lines = supply_lines(
        json!({ "phase": "three_phase_wye" }),
        vec![
            on_line(panel("A", 1.0, 30.0), "A"),
            on_line(panel("B", 1.0, 30.0), "B"),
            on_line(panel("C", 1.0, 30.0), "C"),
        ],
    );
    // Each enclosure's main bonding jumper is sized on its own 30 mm² (2.50.2.9(D)(2)).
    assert_eq!(
        lines[1..6],
        [
            "GEC ≥ 8 mm² Cu",
            "Main bonding jumpers:",
            "A ≥ 8 mm² Cu",
            "B ≥ 8 mm² Cu",
            "C ≥ 8 mm² Cu"
        ]
    );
    // Delta, one 60 mm² set on each pair: every line carries two, 120 mm². Table
    // 2.50.3.17 gives 30 mm² for it (180 mm² in all would be 50 mm²); each enclosure's
    // jumper is sized on its 60 mm², 22 mm² by Table 2.50.5.13(C)(1).
    let lines = supply_lines(
        json!({ "phase": "three_phase_delta" }),
        vec![
            on_line(panel("AB", 1.0, 60.0), "AB"),
            on_line(panel("BC", 1.0, 60.0), "BC"),
            on_line(panel("CA", 1.0, 60.0), "CA"),
        ],
    );
    assert_eq!(
        lines[1..6],
        [
            "GEC ≥ 30 mm² Cu",
            "Main bonding jumpers:",
            "AB ≥ 22 mm² Cu",
            "BC ≥ 22 mm² Cu",
            "CA ≥ 22 mm² Cu"
        ]
    );
}

#[test]
fn an_unsized_supply_conductor_gives_no_gec_size() {
    // 500 kVA at 230 V is 2 174 A: no conductor in Table 3.10.2.6(B)(16) carries it, so
    // the supply's equivalent area, the GEC sized on it and BIG's jumper are unknown.
    let mut big = panel("BIG", 1.0, 0.0);
    big.as_object_mut()
        .unwrap()
        .remove("overrided_conductor_size");
    big["circuit_number"] = json!(2);
    let load = json!({
        "id": "l", "node_type": "load", "parent_id": "BIG", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2, "length": 10,
        "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 500_000 }
    });
    let mut session = Session::default();
    session
        .open(
            json!({}),
            vec![
                json!({ "id": "root", "node_type": "root",
                        "highest_unit_form": { "phase": "one_phase" } }),
                panel("MDP", 1.0, 38.0),
                big,
                load,
            ],
        )
        .unwrap();
    assert_eq!(session.snapshot().computed.rows["BIG"].conductor_size, -1.0);
    let lines = session.riser("root").unwrap().boxes[0].lines.clone();
    assert_eq!(
        lines[1..5],
        [
            "GEC: supply conductors unsized",
            "Main bonding jumpers:",
            "MDP ≥ 14 mm² Cu",
            "BIG: unsized"
        ]
    );
}
