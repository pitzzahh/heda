//! PEC 2017 1.3.2.1(F)(6) arc-flash hazard analysis (PDF p. 41), by the IEEE Std 1584-2002
//! empirical model its FPN No. 3 names, with the risk categories of Appendix H (PDF p. 1107,
//! printed 1081) and the 1.10.1.17(B) service equipment label (PDF p. 45-46).

use heda_core::arc_flash::*;
use heda_core::session::Session;
use serde_json::{json, Value};

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{actual} ≉ {expected}"
    );
}

/// J. Phillips, "Brainfiller Guide for Arc-Flash Hazard Calculations Based on IEEE 1584-2002"
/// (2012), worked example: a 480 V panel, 30 kA bolted, arc in a box, solidly grounded,
/// 25 mm gap, cleared in 1 cycle (0.0167 s) by the upstream 225 A breaker, 18 in (457.2 mm).
#[test]
fn ieee_1584_2002_worked_example_480_v_panel() {
    // Worksheet: lg Ia = 1.22431, Ia = 16.761 kA.
    let ia = arcing_current_ka(30.0, 0.48, Equipment::Panel);
    close(ia.log10(), 1.22431, 5e-6);
    close(ia, 16.761, 5e-4);
    // Worksheet A prints En = 4.82059 cal/cm²; it multiplies by 1.0811 where its own
    // equation slide (and IEEE 1584-2002, per every other source) has 1.081: 4.8193.
    let en = normalized_incident_energy(ia, true, Equipment::Panel);
    close(en, 4.82059, 2e-3);
    // Worksheet B: E = (610/457.2)^1.641 × 0.0167/0.2 × 1.5 × En = 0.96910 cal/cm².
    let energy = incident_energy(en, 0.0167, 457.2, Equipment::Panel);
    close(energy, 0.96910, 5e-4);
    // Boundary worksheet: Step 4 = 610^1.641 / 5 × 0.0835 × 4.184 × 1.5 × 4.8206 = 18 802.98,
    // whose 1/1.641 power is 402.4 mm (the sheet prints 400.9 mm, which its own Step 4 does
    // not give: 18 802.98^(1/1.641) = 402.4).
    close(18802.9832_f64.powf(1.0 / 1.641), 402.4, 0.05);
    close(boundary_mm(en, 0.0167, Equipment::Panel), 402.4, 0.1);
    // At or under 1.2 cal/cm², Appendix H category 0.
    assert_eq!(category(energy), Some(0));
}

/// PEC 2017 Appendix H: 0 ≤ E ≤ 1.2 is 0, 1.2 < E ≤ 4 is 1, 4 < E ≤ 8 is 2, 8 < E ≤ 25 is 3,
/// 25 < E ≤ 40 is 4, 40 < E ≤ 100 is 5 (cal/cm²), checked on the rendered page.
#[test]
fn appendix_h_category_boundaries() {
    let cases = [
        (0.0, Some(0)),
        (1.2, Some(0)),
        (1.21, Some(1)),
        (4.0, Some(1)),
        (4.01, Some(2)),
        (8.0, Some(2)),
        (8.01, Some(3)),
        (25.0, Some(3)),
        (25.01, Some(4)),
        (40.0, Some(4)),
        (40.01, Some(5)),
        (100.0, Some(5)),
        // Appendix H stops at 100 cal/cm²: no PPE category is given above it.
        (100.01, None),
    ];
    for (energy, expected) in cases {
        assert_eq!(category(energy), expected, "{energy} cal/cm²");
    }
}

fn root(phase: &str, transformer_kva: f64) -> Value {
    json!({
        "id": "root", "node_type": "root",
        "highest_unit_form": {
            "distribution_unit": "Utility Service", "phase": phase,
            "utility_sc_kva": 1_000_000, "transformer_kva": transformer_kva,
            "transformer_z_percent": 5
        }
    })
}

fn panel(id: &str, parent: &str, phase: &str, extra: Value) -> Value {
    let mut node = json!({
        "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 4, "pole": "3", "length": 10,
        "conductor_insulation": "THHN-Cu", "conduit_type": "PVC",
        "panel_data": { "name": id, "phase": phase, "ambient_temperature": 30 }
    });
    for (key, value) in extra.as_object().unwrap() {
        node[key] = value.clone();
    }
    node
}

fn study(nodes: Vec<Value>) -> (Vec<Row>, Session) {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap();
    (session.arc_flash(), session)
}

#[test]
fn a_400_v_panel_needs_its_clearing_time_then_gets_energy_and_category() {
    let nodes = vec![
        root("three_phase_wye", 500.0),
        panel("MDP", "root", "three_phase_wye", json!({})),
    ];
    let (rows, mut session) = study(nodes.clone());
    let fault = session.short_circuits()[0].node_fault_current.unwrap();
    let row = &rows[0];
    assert_eq!((row.id.as_str(), row.voltage), ("MDP", 400.0));
    assert_eq!(row.bolted_fault_current, Some(fault));
    // The arcing current is given before any clearing time: the trip curve is read at it.
    let ia = arcing_current_ka(fault / 1000.0, 0.4, Equipment::Panel);
    close(row.arcing_current.unwrap(), ia * 1000.0, 1e-6);
    assert_eq!(row.status, Status::ClearingTimeNotSet);

    let mut timed = nodes;
    timed[1]["arc_flash_clearing_time"] = json!(0.05);
    let (rows, _) = study(timed);
    let en = normalized_incident_energy(ia, true, Equipment::Panel);
    let energy = incident_energy(en, 0.05, 455.0, Equipment::Panel);
    let Status::Computed {
        incident_energy: e,
        boundary_mm: b,
        category: c,
    } = rows[0].status
    else {
        panic!("{:?}", rows[0].status)
    };
    close(e, energy, 1e-9);
    close(b, boundary_mm(en, 0.05, Equipment::Panel), 1e-9);
    assert_eq!(c, category(energy));
}

#[test]
fn switchgear_takes_its_own_gap_exponent_and_610_mm() {
    let nodes = vec![
        root("three_phase_wye", 500.0),
        panel(
            "MDP",
            "root",
            "three_phase_wye",
            json!({ "arc_flash_equipment": "switchgear", "arc_flash_clearing_time": 0.05 }),
        ),
    ];
    let (rows, mut session) = study(nodes);
    let fault = session.short_circuits()[0].node_fault_current.unwrap() / 1000.0;
    let ia = arcing_current_ka(fault, 0.4, Equipment::Switchgear);
    let en = normalized_incident_energy(ia, true, Equipment::Switchgear);
    assert_eq!(rows[0].working_distance_mm, 610.0);
    let Status::Computed {
        incident_energy: e, ..
    } = rows[0].status
    else {
        panic!()
    };
    close(
        e,
        incident_energy(en, 0.05, 610.0, Equipment::Switchgear),
        1e-9,
    );
}

#[test]
fn ieee_1584_2002_leaves_out_single_phase_and_small_240_v_systems() {
    // The model is for three-phase faults only.
    let (rows, _) = study(vec![
        root("one_phase", 100.0),
        panel(
            "LP",
            "root",
            "one_phase",
            json!({ "arc_flash_clearing_time": 0.05 }),
        ),
    ]);
    assert_eq!(rows[0].status, Status::SinglePhase);
    // Below 240 V on a transformer under 125 kVA: outside IEEE 1584-2002's model (its
    // scope note, not a PEC exemption; the sheet words it so).
    let (rows, _) = study(vec![
        root("three_phase_delta", 112.5),
        panel(
            "LP",
            "root",
            "three_phase_delta",
            json!({ "arc_flash_clearing_time": 0.05 }),
        ),
    ]);
    assert_eq!(rows[0].voltage, 230.0);
    assert_eq!(rows[0].status, Status::Below240VUnder125Kva);
    // At 125 kVA or more it is computed, ungrounded delta (K2 = 0).
    let (rows, mut session) = study(vec![
        root("three_phase_delta", 300.0),
        panel(
            "LP",
            "root",
            "three_phase_delta",
            json!({ "arc_flash_clearing_time": 0.05 }),
        ),
    ]);
    let fault = session.short_circuits()[0].node_fault_current.unwrap() / 1000.0;
    let ia = arcing_current_ka(fault, 0.23, Equipment::Panel);
    let en = normalized_incident_energy(ia, false, Equipment::Panel);
    let Status::Computed {
        incident_energy: e, ..
    } = rows[0].status
    else {
        panic!("{:?}", rows[0].status)
    };
    close(e, incident_energy(en, 0.05, 455.0, Equipment::Panel), 1e-9);
}

#[test]
fn no_fault_source_no_analysis() {
    let mut nodes = vec![
        root("three_phase_wye", 500.0),
        panel(
            "MDP",
            "root",
            "three_phase_wye",
            json!({ "arc_flash_clearing_time": 0.05 }),
        ),
    ];
    nodes[0]["highest_unit_form"]["transformer_kva"] = Value::Null;
    let (rows, _) = study(nodes);
    assert_eq!(rows[0].status, Status::NoFaultCurrent);
}

#[test]
fn service_equipment_of_1200_a_or_more_gets_the_1_10_1_17_b_label() {
    let nodes = |at: f64| {
        vec![
            root("three_phase_wye", 1000.0),
            panel(
                "MDP",
                "root",
                "three_phase_wye",
                json!({ "overrided_at": at }),
            ),
            panel(
                "LP",
                "MDP",
                "three_phase_wye",
                json!({ "overrided_at": 1200 }),
            ),
        ]
    };
    let (rows, _) = study(nodes(1200.0));
    let label = |id: &str| rows.iter().find(|r| r.id == id).unwrap().service_label;
    assert!(label("MDP"));
    // LP is not service equipment.
    assert!(!label("LP"));
    let (rows, _) = study(nodes(1000.0));
    assert!(!rows[0].service_label);
    // The equipment rating is its frame: a 1000 A trip in a 1200 A frame is service
    // equipment rated 1200 A or more all the same.
    let nodes = vec![
        root("three_phase_wye", 1000.0),
        panel(
            "MDP",
            "root",
            "three_phase_wye",
            json!({ "overrided_at": 1000, "overrided_ampere_frames": 1200 }),
        ),
    ];
    let (rows, _) = study(nodes);
    assert!(rows[0].service_label);
}

fn arc_flash_sheet(nodes: Vec<Value>) -> Option<Vec<String>> {
    let mut session = Session::default();
    session.open(json!({}), nodes).unwrap();
    session
        .sheet_set_texts("Plant".into(), "2026-12-02".into())
        .unwrap()
        .into_iter()
        .find(|(title, _)| title == "ARC-FLASH HAZARD ANALYSIS")
        .map(|(_, texts)| texts)
}

#[test]
fn prints_the_analysis_and_the_service_label_1_3_2_1_f_6() {
    let nodes = vec![
        root("three_phase_wye", 1000.0),
        panel(
            "MDP",
            "root",
            "three_phase_wye",
            json!({ "overrided_at": 1600, "arc_flash_clearing_time": 0.05 }),
        ),
        panel("LP", "MDP", "three_phase_wye", json!({})),
    ];
    let (rows, _) = study(nodes.clone());
    let texts = arc_flash_sheet(nodes).expect("an arc-flash sheet");
    let has = |text: &str| texts.iter().any(|t| t == text);
    let Status::Computed {
        incident_energy, ..
    } = rows[0].status
    else {
        panic!("{:?}", rows[0].status)
    };
    assert!(has(&format!("{incident_energy:.2}")), "{texts:?}");
    assert!(has("Clearing time not set"));
    // 1.10.1.17(B): nominal voltage, available fault current, clearing time, date.
    assert!(has("SERVICE EQUIPMENT"), "{texts:?}");
    assert!(has("400 V"));
    assert!(has("DATE LABEL APPLIED"));
}

#[test]
fn no_sheet_for_a_dwelling_unit_fpn_1() {
    let lighting = json!({
        "id": "GL", "node_type": "load", "parent_id": "LP", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2, "pole": "1", "length": 10,
        "load_data": {
            "load_description": "General lighting", "load_type": "general_lighting",
            "occupancy": "dwelling", "quantity": 60
        }
    });
    let nodes = vec![
        root("one_phase", 100.0),
        panel("LP", "root", "one_phase", json!({})),
        lighting,
    ];
    assert!(arc_flash_sheet(nodes.clone()).is_none());
    // Offices on the same supply are not a dwelling unit.
    let mut offices = nodes;
    offices[2]["load_data"]["occupancy"] = json!("offices");
    assert!(arc_flash_sheet(offices).is_some());
}
