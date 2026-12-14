//! The permit sheet set (#287): PEC 2017 1.3.1.1 sheet sizes and the 1.3.2.2 title block
//! on the riser diagram, schedules of loads and computation sheets.

use heda_core::session::Session;
use serde_json::{json, Value};

fn project(sheet_size: &str) -> Value {
    json!({
        "id": "p", "root_node_id": "root", "settings": {},
        "title_block": {
            "location": "Lahug, Cebu City", "owner_name": "Maria Santos",
            "engineer_name": "Juan Dela Cruz, PEE", "prc_license_number": "0012345",
            "prc_license_validity": "2028-12-31", "ptr_number": "PTR-1", "tin": "123-456-789-000",
            "sheet_size": sheet_size
        }
    })
}

fn nodes(source: bool) -> Vec<Value> {
    let mut form = json!({ "distribution_unit": "Utility Service", "phase": "one_phase" });
    if source {
        form["utility_sc_kva"] = json!(1_000_000);
        form["transformer_kva"] = json!(100);
        form["transformer_z_percent"] = json!(2.5);
    }
    let panel = |id: &str, parent: &str, circuit: f64| {
        json!({
            "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": circuit,
            "conductor_sets": 1, "conductor_qty": 2, "pole": "2", "length": 20,
            "conductor_insulation": "THHN-Cu", "egc_insulation": "TW-Cu", "conduit_type": "PVC",
            "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30 }
        })
    };
    let load = |id: &str, circuit: f64, extra: Value| {
        let mut node = json!({
            "id": id, "node_type": "load", "parent_id": "LP-1", "circuit_number": circuit,
            "conductor_sets": 1, "conductor_qty": 2, "pole": "1", "length": 15,
            "load_data": { "load_description": id, "load_type": "lighting_load", "quantity": 1, "varies": 400 }
        });
        for (key, value) in extra.as_object().unwrap() {
            node[key] = value.clone();
        }
        node
    };
    vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form": form }),
        panel("MDP", "root", 1.0),
        panel("LP-1", "MDP", 1.0),
        load("Lights", 1.0, json!({})),
        // The engineer set this breaker to 30 A.
        load("Outlets", 2.0, json!({ "overrided_at": 30 })),
    ]
}

fn sheets(sheet_size: &str, source: bool) -> Vec<(String, Vec<String>)> {
    let mut session = Session::default();
    session.open(project(sheet_size), nodes(source)).unwrap();
    session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap()
}

#[test]
fn every_sheet_carries_the_1_3_2_2_title_block() {
    let sheets = sheets("760x1000", true);
    let titles: Vec<&str> = sheets.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "LEGEND AND GENERAL NOTES",
            "RISER DIAGRAM",
            "SCHEDULE OF LOADS",
            "VOLTAGE DROP CALCULATION",
            "SHORT CIRCUIT CALCULATION",
            // Its panels are single-phase, which the sheet says IEEE 1584-2002 leaves out.
            "ARC-FLASH HAZARD ANALYSIS"
        ]
    );
    let count = sheets.len();
    for (i, (title, texts)) in sheets.iter().enumerate() {
        let has = |text: &str| texts.iter().any(|t| t == text);
        // (A) project and location, (B) owner, (C) sheet title, (D) the PEE with PRC
        // license and validity, PTR and TIN, (E) scale and date, (F) sheet number.
        for text in [
            "Sunrise Apartment",
            "Lahug, Cebu City",
            "Maria Santos",
            title.as_str(),
            "Juan Dela Cruz, PEE",
            "PRC License No.: 0012345   Valid until: 2028-12-31",
            "PTR No.: PTR-1   TIN: 123-456-789-000",
            "NTS",
            "2026-11-19",
            &format!("E-{}", i + 1),
            &format!("{} of {count}", i + 1),
        ] {
            assert!(has(text), "sheet {} lacks {text:?}", i + 1);
        }
    }
}

#[test]
fn prints_each_schedule_and_marks_overrides() {
    let sheets = sheets("760x1000", true);
    let schedule = &sheets[2].1;
    let has = |text: &str| schedule.iter().any(|t| t == text);
    for heading in [
        "PANELBOARD SCHEDULE: Utility Service",
        "PANELBOARD SCHEDULE: MDP",
        "PANELBOARD SCHEDULE: LP-1",
        "SUPPLY: 1P + E, 230V, 60Hz",
        "FROM: MDP",
        // MDP is fed from the supply the user named, not always a transformer.
        "FROM: Utility Service",
    ] {
        assert!(has(heading), "missing {heading:?}");
    }
    // The overridden breaker reads 30* and the sheet explains the mark.
    assert!(has("30*"));
    assert!(has(
        "* Set by the engineer (override), not the computed value."
    ));
    // Panels total their circuits; the root (the supply) does not.
    assert_eq!(schedule.iter().filter(|t| *t == "TOTAL").count(), 2);
    // Nothing on the other sheets is overridden.
    assert!(!sheets[3].1.iter().any(|t| t.starts_with("* Set by")));
}

#[test]
fn draws_the_riser_with_its_feeder_labels() {
    let sheets = sheets("760x1000", true);
    let riser = &sheets[1].1;
    assert!(riser.iter().any(|t| t == "Utility Service"));
    assert!(riser
        .iter()
        .any(|t| t.starts_with("CKT 1: ") && t.ends_with(" AF, 2P")));
    assert!(riser.iter().any(|t| t.starts_with("Ampacity/load: ")));
}

#[test]
fn skips_the_short_circuit_sheet_without_a_fault_source() {
    let sheets = sheets("760x1000", false);
    assert!(sheets
        .iter()
        .all(|(title, _)| title != "SHORT CIRCUIT CALCULATION"));
}

#[test]
fn writes_a_pdf_on_the_chosen_1_3_1_1_sheet() {
    for (size, media_box) in [
        ("760x1000", "/MediaBox[0 0 2834.6458 2154.3308]"),
        ("A3", "/MediaBox[0 0 1190.5511 841.8898]"),
    ] {
        let mut session = Session::default();
        session
            .open(project(size), small_dwelling(nodes(true)))
            .unwrap();
        let pdf = session
            .sheet_set("Sunrise Apartment".into(), "2026-11-19".into())
            .unwrap();
        if let Ok(path) = std::env::var("SHEET_SET_OUT") {
            std::fs::write(format!("{path}-{size}.pdf"), &pdf).unwrap();
        }
        assert!(pdf.starts_with(b"%PDF-"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains(media_box), "{size}: no {media_box}");
    }
}

#[test]
fn prints_a_dash_for_a_conductor_beyond_the_table_on_the_short_circuit_sheet() {
    let mut nodes = nodes(true);
    // No insulation takes a 100 °C ambient (Table 3.10.2.6(B)(2)(a) has no factor): no
    // conductor size (-1) for LP-1's circuits.
    nodes[2]["panel_data"]["ambient_temperature"] = json!(100);
    let mut session = Session::default();
    session.open(project("760x1000"), nodes).unwrap();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    let (_, texts) = sheets
        .iter()
        .find(|(title, _)| title == "SHORT CIRCUIT CALCULATION")
        .expect("a short circuit sheet");
    assert!(!texts.iter().any(|t| t == "-1"), "{texts:?}");
}

#[test]
fn repeats_the_panel_name_when_a_schedule_runs_onto_the_next_sheet() {
    let mut nodes = nodes(false);
    for circuit in 3..=80 {
        nodes.push(json!({
            "id": format!("L{circuit}"), "node_type": "load", "parent_id": "LP-1",
            "circuit_number": circuit, "conductor_sets": 1, "conductor_qty": 2, "pole": "1",
            "length": 15,
            "load_data": { "load_description": format!("L{circuit}"), "load_type": "lighting_load", "quantity": 1, "varies": 10 }
        }));
    }
    let mut session = Session::default();
    session.open(project("500x760"), nodes).unwrap();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    assert!(sheets.iter().any(|(_, texts)| texts
        .iter()
        .any(|t| t == "PANELBOARD SCHEDULE: LP-1 (cont.)")));
}

/// The project marked as a dwelling unit of at most 50 m², which A3 needs (1.3.1.1(C)).
fn small_dwelling(mut nodes: Vec<Value>) -> Vec<Value> {
    nodes[0]["highest_unit_form"]["small_dwelling"] = json!(true);
    nodes
}

#[test]
fn refuses_a3_for_a_project_not_marked_a_small_dwelling_1_3_1_1_c() {
    // 1.3.1.1(C) permits A3 only for a dwelling unit of at most 50 m² (with at most
    // 3680 VA); heda cannot measure the floor area, so the project says it.
    let mut session = Session::default();
    session.open(project("A3"), nodes(false)).unwrap();
    let error = session
        .sheet_set("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap_err();
    assert!(
        error.contains("50 m²") && error.contains("1.3.1.1(C)"),
        "{error}"
    );
}

#[test]
fn refuses_a3_above_3680_va_1_3_1_1_c() {
    let mut nodes = small_dwelling(nodes(false));
    // A 4000 VA load takes the unit past 3680 VA.
    nodes[3]["load_data"]["varies"] = json!(4000);
    let mut session = Session::default();
    session.open(project("A3"), nodes).unwrap();
    let error = session
        .sheet_set("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap_err();
    assert!(error.contains("1.3.1.1(C)"), "{error}");
}

#[test]
fn refuses_a3_while_a_load_is_unsized_1_3_1_1_c() {
    // 1.3.1.1(C) caps A3 at a total load of 3680 VA; a load with no rating counts as
    // 0 VA, so the total can't be checked until every load is sized.
    let mut unrated = small_dwelling(nodes(false));
    unrated[3]["load_data"]
        .as_object_mut()
        .unwrap()
        .remove("varies");
    let mut session = Session::default();
    session.open(project("A3"), unrated).unwrap();
    let error = session
        .sheet_set("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap_err();
    assert!(
        error.contains("Lights") && error.contains("1.3.1.1(C)"),
        "{error}"
    );
    // The same project with every load sized (2 × 400 VA) may use A3.
    let mut session = Session::default();
    session
        .open(project("A3"), small_dwelling(nodes(false)))
        .unwrap();
    session
        .sheet_set("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
}

#[test]
fn dispatch_file_writes_the_sheet_set() {
    let mut session = Session::default();
    session.open(project("760x1000"), nodes(true)).unwrap();
    let pdf = heda_core::dispatch::dispatch_file(
        &mut session,
        "sheet_set",
        json!({ "project_name": "Sunrise Apartment", "date": "2026-11-19" }),
    )
    .unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(heda_core::dispatch::dispatch_file(&mut session, "nope", json!({})).is_err());
}

#[test]
fn prints_the_overload_column_only_with_a_nameplate_motor() {
    assert!(!sheets("760x1000", true)[2]
        .1
        .iter()
        .any(|t| t == "OVERLOAD (A)"));
    let mut nodes = nodes(true);
    nodes.push(json!({
        "id": "Pump", "node_type": "load", "parent_id": "LP-1", "circuit_number": 3,
        "conductor_sets": 1, "conductor_qty": 2, "pole": "1",
        "load_data": { "load_description": "Pump", "load_type": "one_phase_motor_horse_power",
            "quantity": 1, "varies": 8, "nameplate_current": 7.2, "nameplate_marked": true }
    }));
    let mut session = Session::default();
    session.open(project("760x1000"), nodes).unwrap();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    // PEC 2017 4.30.3.2(A)(1): 7.2 A × 1.25 = 9 A.
    let schedule = &sheets[2].1;
    let at = schedule
        .iter()
        .position(|t| t == "OVERLOAD (A)")
        .expect("header");
    assert!(schedule[at..].iter().any(|t| t == "9"));
}

#[test]
fn a_long_owner_name_prints_in_full_in_the_title_block() {
    // 1.3.2.2(B) names the owner: 119 characters (the field takes 120) wrap past two
    // lines on A3, and every word still prints.
    let owner = (1..=24)
        .map(|n| format!("w{n:03}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut project = project("A3");
    project["title_block"]["owner_name"] = json!(owner);
    let mut session = Session::default();
    session.open(project, small_dwelling(nodes(false))).unwrap();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    let printed = sheets[0].1.join(" ");
    for word in owner.split(' ') {
        assert!(printed.contains(word), "owner word {word:?} is missing");
    }
}

/// The schedule sheet after `extra` loads join LP-1, on a `phase` supply and MDP.
fn schedule_with(phase: &str, extra: Vec<Value>) -> Vec<String> {
    let mut nodes = nodes(true);
    nodes[0]["highest_unit_form"]["phase"] = json!(phase);
    nodes[1]["panel_data"]["phase"] = json!(phase);
    nodes.extend(extra);
    let mut session = Session::default();
    session.open(project("760x1000"), nodes).unwrap();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    sheets
        .into_iter()
        .find(|(title, _)| title == "SCHEDULE OF LOADS")
        .unwrap()
        .1
}

fn motor(id: &str, parent: &str, circuit: f64, load_data: Value) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": circuit,
        "conductor_sets": 1, "conductor_qty": 2, "pole": "2", "load_data": load_data
    })
}

/// The cells of the table row that starts at `description`.
fn row_after<'a>(texts: &'a [String], description: &str) -> &'a [String] {
    let at = texts
        .iter()
        .rposition(|t| t == description)
        .unwrap_or_else(|| panic!("no row {description:?}"));
    &texts[at..]
}

#[test]
fn lists_motor_type_horsepower_flc_lrc_and_phases_1_3_2_1_e_1_g_2() {
    let schedule = schedule_with(
        "one_phase",
        vec![
            motor(
                "Pump",
                "LP-1",
                3.0,
                json!({ "load_description": "1 - Pump",
                "load_type": "one_phase_motor_horse_power", "quantity": 1, "varies": "8",
                "horsepower": "1" }),
            ),
            // An older file kept only the full-load current: Table 4.30.14.2 maps 4.9 A back to 1/2 HP.
            motor(
                "Fan",
                "LP-1",
                4.0,
                json!({ "load_description": "1 - Fan",
                "load_type": "one_phase_motor_horse_power", "quantity": 1, "varies": "4.9" }),
            ),
        ],
    );
    assert!(schedule.iter().any(|t| t == "MOTOR LOADS: LP-1"));
    for header in ["TYPE", "RATING (HP)", "PHASES", "FLC (A)", "LRC (A)"] {
        assert!(schedule.iter().any(|t| t == header), "no {header:?}");
    }
    // 1 HP: FLC 8 A (Table 4.30.14.2, 230 V), LRC 48 A (Table 4.30.14.5(A), 230 V).
    assert_eq!(
        row_after(&schedule, "1 - Pump")[..7],
        ["1 - Pump", "Single-phase AC", "1", "1", "230", "8", "48"]
    );
    // 1/2 HP: FLC 4.9 A, LRC 29.4 A.
    assert_eq!(
        row_after(&schedule, "1 - Fan")[..7],
        [
            "1 - Fan",
            "Single-phase AC",
            "1/2",
            "1",
            "230",
            "4.9",
            "29.4"
        ]
    );
    // No motor on MDP: no motor table for it.
    assert!(!schedule.iter().any(|t| t == "MOTOR LOADS: MDP"));
}

#[test]
fn gives_a_polyphase_lrc_only_for_design_b_c_d_table_4_30_14_5_b() {
    let schedule = schedule_with(
        "three_phase_wye",
        vec![
            motor(
                "M1",
                "MDP",
                2.0,
                json!({ "load_description": "1 - Compressor",
                "load_type": "three_phase_motor_horse_power", "quantity": 1, "varies": "18",
                "horsepower": "10", "motor_type": "design_b" }),
            ),
            // No design letter: Table 4.30.14.5(B) covers Design B, C and D only.
            motor(
                "M2",
                "MDP",
                3.0,
                json!({ "load_description": "1 - Blower",
                "load_type": "three_phase_motor_horse_power", "quantity": 1, "varies": "18",
                "horsepower": "10" }),
            ),
        ],
    );
    // 10 HP at 400 V: FLC 18 A (Table 4.30.14.4), LRC 107 A (Table 4.30.14.5(B)).
    assert_eq!(
        row_after(&schedule, "1 - Compressor")[..7],
        ["1 - Compressor", "Design B", "10", "3", "400", "18", "107"]
    );
    assert_eq!(
        row_after(&schedule, "1 - Blower")[..7],
        ["1 - Blower", "Squirrel cage", "10", "3", "400", "18", "-"]
    );
}

#[test]
fn prints_a_three_phase_panel_s_line_currents_1_3_2_1_e_3_e() {
    // MDP (3P-Y) feeds LP-1 (800 VA on phase A) and a 10 HP motor of 18 A at 400 V:
    // 1.732 × 400 × 18 = 12 470.4 VA, a third (4156.8 VA) on each phase.
    // Line A: (800 + 4156.8) / 230 = 21.55 A; B and C: 4156.8 / 230 = 18.07 A.
    let schedule = schedule_with(
        "three_phase_wye",
        vec![motor(
            "M1",
            "MDP",
            2.0,
            json!({ "load_description": "1 - Compressor",
                "load_type": "three_phase_motor_horse_power", "quantity": 1, "varies": "18" }),
        )],
    );
    assert!(
        schedule
            .iter()
            .any(|t| t == "LINE CURRENT: A 21.55 A, B 18.07 A, C 18.07 A"),
        "{schedule:?}"
    );
}

#[test]
fn counts_lighting_and_receptacle_outlets_per_circuit_1_3_2_1_e_2() {
    let schedule = schedule_with(
        "one_phase",
        vec![
            json!({
                "id": "CO", "node_type": "load", "parent_id": "LP-1", "circuit_number": 3,
                "conductor_sets": 1, "conductor_qty": 2, "pole": "1", "conduit_type": "PVC",
                "load_data": { "load_description": "4 - Outlets", "load_type": "convenience_outlet",
                    "quantity": 4, "varies": 180 }
            }),
            json!({
                "id": "LA", "node_type": "load", "parent_id": "LP-1", "circuit_number": 4,
                "conductor_sets": 1, "conductor_qty": 2, "pole": "1", "conduit_type": "PVC",
                "load_data": { "load_description": "6 - Lamps", "load_type": "lighting_load",
                    "quantity": 6, "varies": 50 }
            }),
        ],
    );
    assert!(schedule.iter().any(|t| t == "OUTLETS"));
    assert!(schedule.iter().any(|t| t == "Lighting"));
    assert!(schedule.iter().any(|t| t == "Receptacle"));
    // The row ends with its conduit type, then its outlet counts (no lighting outlets,
    // so that cell prints nothing): 4 receptacle outlets.
    let row = row_after(&schedule, "4 - Outlets");
    let pvc = row.iter().position(|t| t == "PVC").unwrap();
    assert_eq!(row[pvc + 1], "4");
    // A lighting load of 6 outlets: 6 lighting outlets, no receptacle outlets.
    let row = row_after(&schedule, "6 - Lamps");
    let pvc = row.iter().position(|t| t == "PVC").unwrap();
    assert_eq!(row[pvc + 1], "6");
}

#[test]
fn draws_the_appendix_a_legend_of_the_symbols_used_1_3_2_1_b() {
    let sheets = sheets("760x1000", true);
    let (title, legend) = &sheets[0];
    assert_eq!(title, "LEGEND AND GENERAL NOTES");
    // Appendix A (rendered PDF pp. 971-973) item names, for what the riser draws: the
    // fixture has a transformer, a meter, MDP and LP-1 (lighting), no power panelboard.
    for item in [
        "LEGEND",
        "1.3 Ground (Earth)",
        "1.7 Kilowatt-Hour Meter",
        "1.11 Circuit Breaker",
        "1.14 Main Distribution Panelboard (MDP)",
        "1.16 Lighting Panelboard (LP)",
        "1.37 Wiring Symbols (cross-lines indicate number of wires)",
        "3.1 Transformer with Two Separate Windings",
    ] {
        assert!(legend.iter().any(|t| t == item), "no {item:?}: {legend:?}");
    }
    assert!(!legend.iter().any(|t| t.starts_with("1.15")));
    // Without a fault source the project has no transformer to show.
    let sheets = self::sheets("760x1000", false);
    assert!(!sheets[0].1.iter().any(|t| t.starts_with("3.1")));
}

#[test]
fn writes_the_general_notes_heda_has_the_data_for_1_3_2_1_c() {
    let sheets = sheets("760x1000", true);
    let notes = &sheets[0].1;
    let has = |text: &str| notes.iter().any(|t| t == text);
    assert!(has("GENERAL NOTES"));
    // (1) nature of service: phases, wires, voltage and frequency.
    assert!(
        has("(1) Nature of electrical service: single-phase, 2-wire plus equipment grounding conductor, 230 V, 60 Hz, from the Utility Service."),
        "{notes:?}"
    );
    // (2)(a), (b): MDP (on the supply) and LP-1 are THHN-Cu in PVC; the loads name no wire.
    assert!(has("(2) Type of wiring:"));
    assert!(has("a. Service entrance: THHN-Cu in PVC conduit."));
    assert!(has("b. Feeders and sub-feeders: THHN-Cu in PVC conduit."));
    assert!(has("c. Branch circuits: not specified."));
    // PVC is not a health care or hazardous location wiring method.
    assert!(has("d. PVC conduit is not for health care patient care spaces (metal raceway, PEC 2017 5.17.2.4(A)) or hazardous locations (5.0 to 5.16)."));
    // (4) grounding, (5) the main disconnecting means: MDP's breaker.
    assert!(notes
        .iter()
        .any(|t| t.starts_with("(4) System grounding: ")));
    assert!(
        notes.iter().any(
            |t| t.starts_with("(5) Main disconnecting means: MDP, circuit breaker ")
                && t.contains(" AF, 2P.")
        ),
        "{notes:?}"
    );
    // What heda does not size, each with its clause.
    assert!(has(
        "Not sized by heda; size by the clause named: mobile-home and RV parks (PEC 2017 5.50.3.2, 5.51.6.3); health care wiring methods (5.17; metal raceway in patient care spaces, 5.17.2.4(A)); hazardous locations (5.0 to 5.16); fire pump feeders and their locked-rotor sizing (6.95.1.4); X-ray equipment (6.60.1.6); grounding electrode conductor reductions by electrode type (2.50.3.17(A) to (C)), heda giving the full Table 2.50.3.17 size; elevator selective coordination (6.20.7.2); fire pump feeder-source transformers (6.95.1.3(C)); health care life-safety branch coordination under Article 7.0 (5.17.3.2)."
    ));
}

#[test]
fn prints_the_protection_coordination_study_1_3_2_1_f_5() {
    // Without a panel of a 7.0.6.3-type system there is nothing to coordinate: no sheet.
    assert!(sheets("760x1000", true)
        .iter()
        .all(|(title, _)| title != "PROTECTION COORDINATION"));
    // LP-1 marked as an emergency system: its main and its circuits pair with every
    // supply-side device (7.0.6.3). LP-1 alone on MDP is the series Exception; Lights'
    // 15 A breaker is not selective with LP-1's 15 A main, and with MDP's 30 A prints the
    // engineer's documented selection.
    let mut nodes = nodes(true);
    nodes[2]["panel_data"]["system"] = json!("emergency");
    nodes[3]["coordination_reference"] = json!("Maker selectivity table T-1");
    let mut session = Session::default();
    session.open(project("760x1000"), nodes).unwrap();
    let pairs = session.coordination();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-11-19".into())
        .unwrap();
    let (_, texts) = sheets
        .iter()
        .find(|(title, _)| title == "PROTECTION COORDINATION")
        .expect("a coordination sheet");
    let has = |text: &str| texts.iter().any(|t| t == text);
    assert!(has("7.0.6.3"));
    assert!(has("Exempt: in series, nothing in parallel"));
    let lights = pairs
        .iter()
        .find(|p| p.downstream.id == "Lights" && p.upstream.id == "MDP")
        .unwrap();
    assert_eq!(
        (lights.downstream.at, lights.upstream.at),
        (Some(15.0), Some(30.0))
    );
    assert!(has("Not selective: rated at or above supply side"));
    assert!(has("Documented: Maker selectivity table T-1"), "{texts:?}");
    // One row per pair.
    assert_eq!(
        texts.iter().filter(|t| t.as_str() == "7.0.6.3").count(),
        pairs.len()
    );
}

/// The fixture with a 12 000 VA receptacle circuit of two outlets on LP-1 (52.17 A, past a
/// multioutlet circuit's 50 A, PEC 2017 2.10.2.1) and no length on "Lights"; also the
/// Shop row's breaker warning.
fn with_warnings() -> (Session, String) {
    let mut nodes = nodes(true);
    nodes.push(json!({
        "id": "Shop", "node_type": "load", "parent_id": "LP-1", "circuit_number": 3,
        "conductor_sets": 1, "conductor_qty": 2, "pole": "1", "length": 15,
        "load_data": { "load_description": "Shop", "load_type": "convenience_outlet",
            "quantity": 2, "varies": 6000, "continuous": false }
    }));
    let lights = nodes.iter_mut().find(|n| n["id"] == "Lights").unwrap();
    lights.as_object_mut().unwrap().remove("length");
    let mut session = Session::default();
    let row = session.open(project("760x1000"), nodes).unwrap().rows["Shop"].clone();
    let warning = row.breaker_warning.expect("the multioutlet circuit warns");
    (session, warning)
}

#[test]
fn numbers_row_warnings_and_voltage_drop_notes_under_their_tables() {
    let (mut session, warning) = with_warnings();
    let sheets = session
        .sheet_set_texts("Sunrise Apartment".into(), "2026-12-10".into())
        .unwrap();
    let on = |title: &str| -> Vec<String> {
        sheets
            .iter()
            .filter(|(t, _)| t == title)
            .flat_map(|(_, texts)| texts.clone())
            .collect()
    };
    let schedules = on("SCHEDULE OF LOADS");
    let notes_of = |texts: &[String]| -> Vec<String> {
        texts
            .iter()
            .filter(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.contains(". "))
            .cloned()
            .collect()
    };
    assert!(schedules.iter().any(|t| t == "NOTES"));
    // Only LP-1 warns: its one note, numbered from 1 under its schedule.
    assert_eq!(notes_of(&schedules), [format!("1. {warning}")]);
    let drops = on("VOLTAGE DROP CALCULATION");
    assert!(drops.iter().any(|t| t == "NOTES"));
    assert!(drops
        .iter()
        .any(|t| t == "1. Total drop unknown: the length of Lights is not set"));
}

#[test]
fn the_sheet_set_with_notes_is_the_same_file_twice() {
    let (mut session, _) = with_warnings();
    let first = session.sheet_set("Sunrise Apartment".into(), "2026-12-10".into());
    let second = session.sheet_set("Sunrise Apartment".into(), "2026-12-10".into());
    assert!(first.as_ref().is_ok_and(|bytes| bytes.starts_with(b"%PDF")));
    assert_eq!(first, second);
}
