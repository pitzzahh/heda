//! PEC 2017 Table 2.20.3.3 (rendered PDF p. 79): the demand factors that "shall apply to
//! that portion of the total branch-circuit load calculated for general illumination"
//! (2.20.3.3) of a feeder or service, never to the branch circuits; and 2.20.3.23
//! (PDF p. 82), which keeps a dwelling unit over 150 m² at 100 %.

use heda_core::session::Session;
use serde_json::{json, Value};

fn root() -> Value {
    json!({ "id": "root", "node_type": "root",
        "highest_unit_form": { "phase": "one_phase", "is_service": false } })
}

fn panel(id: &str, parent: &str) -> Value {
    json!({
        "id": id, "node_type": "panel", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2,
        "panel_data": { "name": id, "phase": "one_phase", "ambient_temperature": 30 }
    })
}

fn lighting(id: &str, parent: &str, occupancy: &str, area: f64, continuous: bool) -> Value {
    let unit_load = match occupancy {
        "dwelling" => 24.0,
        "warehouses" => 2.0,
        _ => 16.0,
    };
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": "general_lighting", "quantity": area,
            "varies": unit_load, "continuous": continuous, "occupancy": occupancy }
    })
}

fn at(nodes: Vec<Value>, id: &str) -> f64 {
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    all.rows[id].at
}

/// Four apartments of 145 m² on one feeder, each 145 × 24 = 3480 VA on its own panel
/// "{parent}{n}" (the rows on one panel are one dwelling unit's, 2.40.2.4(B)), as a
/// general lighting row "{parent}{n}L".
fn apartments(parent: &str, continuous: bool) -> Vec<Vec<Value>> {
    (1..=4)
        .map(|n| {
            let unit = format!("{parent}{n}");
            vec![
                panel(&unit, parent),
                lighting(&format!("{unit}L"), &unit, "dwelling", 145.0, continuous),
            ]
        })
        .collect()
}

#[test]
fn dwelling_lighting_takes_table_2_20_3_3_on_the_feeder() {
    // 13 920 VA: first 3000 at 100 % + 10 920 at 35 % = 6822 VA, 29.66 A → 30 A. At 100 %
    // it would be 60.52 A → 70 A.
    let mut nodes = vec![root(), panel("P", "root")];
    nodes.extend(apartments("P", false).concat());
    assert_eq!(at(nodes, "P"), 30.0);
}

#[test]
fn the_demand_keeps_125_percent_of_the_continuous_part() {
    // 2.15.1.2(A)(1) after Table 2.20.3.3: 6822 VA × 1.25 = 8527.5 VA, 37.08 A → 40 A.
    let mut nodes = vec![root(), panel("P", "root")];
    nodes.extend(apartments("P", true).concat());
    assert_eq!(at(nodes, "P"), 40.0);
}

#[test]
fn branch_circuits_keep_their_full_load() {
    // 2.20.3.3: "They shall not be applied in determining the number of branch circuits."
    // 3480 VA / 230 V = 15.13 A on a 20 A multioutlet circuit, demand or not.
    let mut nodes = vec![root(), panel("P", "root")];
    nodes.extend(apartments("P", false).concat());
    assert_eq!(at(nodes, "P1L"), 20.0);
}

#[test]
fn a_feeder_takes_the_demand_on_all_the_lighting_below_it() {
    // Two sub-panels of two apartments: each 6960 VA → 3000 + 3960 × 35 % = 4386 VA,
    // 19.07 A → 20 A. The feeder above takes Table 2.20.3.3 once on all 13 920 VA:
    // 6822 VA → 30 A, not 2 × 4386 = 8772 VA → 40 A.
    let mut nodes = vec![root(), panel("P", "root"), panel("A", "P"), panel("B", "P")];
    nodes.extend(apartments("A", false).into_iter().take(2).flatten());
    nodes.extend(apartments("B", false).into_iter().take(2).flatten());
    assert_eq!(at(nodes.clone(), "A"), 20.0);
    assert_eq!(at(nodes, "P"), 30.0);
}

#[test]
fn a_dwelling_over_150_m2_keeps_its_lighting_at_100_percent_2_20_3_23() {
    // App. D Ex. D5 5.2 (PDF 1074, printed 1048): 250 m² × 24 = 6000 VA at 100 %:
    // 26.09 A → 30 A. Table 2.20.3.3 would give 3000 + 3000 × 35 % = 4050 VA → 20 A.
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 250.0, false),
    ];
    assert_eq!(at(nodes, "P"), 30.0);
}

#[test]
fn a_dwelling_over_150_m2_on_two_rows_keeps_100_percent_2_20_3_23() {
    // 2.20.3.23 (PDF 82, printed 59) is on the dwelling unit's floor area, however many
    // rows carry it; the rows on one panel are one unit's (2.40.2.4(B), PDF 113: each
    // occupant has ready access to the devices protecting its own conductors). 200 m² as
    // 2 × 100 m² = 4800 VA at 100 %: 20.87 A → 25 A. Table 2.20.3.3 would give 3000 +
    // 1800 × 35 % = 3630 VA, 15.78 A → 20 A.
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L1", "P", "dwelling", 100.0, false),
        lighting("L2", "P", "dwelling", 100.0, false),
    ];
    assert_eq!(at(nodes, "P"), 25.0);
}

/// 2.20.3.23 (PDF 82, printed 59) is over 150 m²: at exactly 150 m² Table 2.20.3.3
/// still applies (3600 VA → 3000 + 600 × 35 % = 3210 VA, 13.96 A → 15 A); at 151 m²
/// the unit keeps 100 % (3624 VA, 15.76 A → 20 A).
#[test]
fn dwelling_150_m2_takes_the_table_151_m2_keeps_100_percent_2_20_3_23() {
    let feeder_va = |area: f64| {
        let nodes = vec![
            root(),
            panel("P", "root"),
            lighting("L", "P", "dwelling", area, false),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        all.rows["P"].feeder_load.unwrap() * 230.0
    };
    assert!((feeder_va(150.0) - 3210.0).abs() < 1e-6);
    assert!((feeder_va(151.0) - 3624.0).abs() < 1e-6);
}

#[test]
fn a_dwelling_area_verdict_survives_unrelated_edits_and_tracks_area_edits() {
    // The unit's area is cached across edits: an edit that leaves it alone keeps the
    // verdict, an edit that changes it (either way) is picked up at once.
    let mut session = Session::default();
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 151.0, false),
    ];
    session.open(json!({}), nodes).unwrap();
    let feeder_va = |rows: &std::collections::HashMap<
        String,
        heda_core::load_schedule::LoadRow,
    >| { rows["P"].feeder_load.unwrap() * 230.0 };
    let touched = session
        .put(vec![lighting("L", "P", "dwelling", 151.0, false)])
        .unwrap();
    assert!((feeder_va(&touched.rows) - 3624.0).abs() < 1e-6);
    let touched = session
        .put(vec![lighting("L", "P", "dwelling", 150.0, false)])
        .unwrap();
    assert!((feeder_va(&touched.rows) - 3210.0).abs() < 1e-6);
    let touched = session
        .put(vec![lighting("L", "P", "dwelling", 151.0, false)])
        .unwrap();
    assert!((feeder_va(&touched.rows) - 3624.0).abs() < 1e-6);
}

#[test]
fn a_dwelling_over_150_m2_across_its_sub_panels_keeps_100_percent_2_20_3_23() {
    // 2.20.3.23 (PDF 82, printed 59): a panel with its own dwelling lighting is one dwelling
    // unit with everything below it. 250 m² as 125 m² on P and 125 m² on its sub-panel S1:
    // 6000 VA at 100 %, 26.09 A → 30 A, not Table 2.20.3.3's 4050 VA, 17.61 A → 20 A.
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 125.0, false),
        panel("S1", "P"),
        lighting("S1L", "S1", "dwelling", 125.0, false),
    ];
    assert_eq!(at(nodes, "P"), 30.0);
}

/// 2.20.3.23 (PDF 82, printed 59) puts a dwelling unit over 150 m² at 100 % on its feeder
/// and service loads, sub-feeders inside the unit included: 10 m² on P and 145 m² on its
/// sub-panel S1 are one 155 m² unit, so S1's own feeder keeps 3480 VA, 15.13 A → 20 A,
/// not Table 2.20.3.3's 3168 VA, 13.77 A → 15 A.
#[test]
fn a_sub_feeder_inside_a_dwelling_over_150_m2_keeps_100_percent_2_20_3_23() {
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 10.0, false),
        panel("S1", "P"),
        lighting("S1L", "S1", "dwelling", 145.0, false),
    ];
    assert_eq!(at(nodes.clone(), "P"), 20.0);
    assert_eq!(at(nodes, "S1"), 20.0);
}

#[test]
fn dwelling_lighting_only_on_sub_panels_stays_separate_units() {
    // Two 125 m² units on their own panels under P, none on P (an apartment feeder): each
    // unit is under 150 m², so Table 2.20.3.3 takes 6000 VA to 4050 VA, 17.61 A → 20 A.
    let nodes = vec![
        root(),
        panel("P", "root"),
        panel("S1", "P"),
        lighting("S1L", "S1", "dwelling", 125.0, false),
        panel("S2", "P"),
        lighting("S2L", "S2", "dwelling", 125.0, false),
    ];
    assert_eq!(at(nodes, "P"), 20.0);
}

#[test]
fn warehouses_take_their_row_hospitals_and_hotels_stay_at_100_percent() {
    let feeder = |occupancy, area| {
        let nodes = vec![
            root(),
            panel("P", "root"),
            lighting("L", "P", occupancy, area, false),
        ];
        at(nodes, "P")
    };
    // Warehouse, 10 000 m² × 2 = 20 000 VA: 12 500 + 7500 at 50 % = 16 250 VA,
    // 70.65 A → 80 A.
    assert_eq!(feeder("warehouses", 10_000.0), 80.0);
    // Table 2.20.3.3 footnote *: the hospital and hotel rows do not apply where all the
    // lighting is used at once, which heda cannot tell, so they stay at 100 %. Hospital,
    // 1000 m² × 16 = 16 000 VA, 69.57 A → 70 A; hotel, 2000 m² × 16 = 32 000 VA,
    // 139.13 A → 150 A.
    assert_eq!(feeder("hospitals", 1000.0), 70.0);
    assert_eq!(feeder("hotels", 2000.0), 150.0);
    // A restaurant is "All others", 100 %: 1000 m² × 16 = 16 000 VA, 69.57 A → 70 A.
    assert_eq!(feeder("restaurants", 1000.0), 70.0);
}

#[test]
fn a_three_phase_feeder_takes_the_demand_off_each_phase() {
    // 400Y/230 V, one 145 m² apartment panel (3480 VA) on each phase: 10 440 VA → 3000 + 7440 ×
    // 35 % = 5604 VA, 1868 VA a phase, 8.12 A → 15 A. At 100 %: 15.13 A → 20 A.
    let mut nodes = vec![
        json!({ "id": "root", "node_type": "root",
            "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
        json!({
            "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 4,
            "panel_data": { "name": "P", "phase": "three_phase_wye", "ambient_temperature": 30 }
        }),
    ];
    for phase in ["A", "B", "C"] {
        let mut apartment = panel(phase, "P");
        apartment["phase_assignment"] = json!(phase);
        nodes.push(apartment);
        nodes.push(lighting(
            &format!("{phase}L"),
            phase,
            "dwelling",
            145.0,
            false,
        ));
    }
    assert_eq!(at(nodes, "P"), 15.0);
}

fn appliance(
    id: &str,
    parent: &str,
    load_type: &str,
    units: f64,
    va: f64,
    kind: Option<&str>,
) -> Value {
    json!({
        "id": id, "node_type": "load", "parent_id": parent, "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": load_type, "quantity": units, "varies": va,
            "continuous": false, "appliance": kind }
    })
}

/// The feeder load of panel "P" holding `loads`, in VA at 230 V.
fn feeder_va(loads: Vec<Value>) -> f64 {
    let mut nodes = vec![root(), panel("P", "root")];
    nodes.extend(loads);
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    all.rows["P"].feeder_load.unwrap() * 230.0
}

/// PEC 2017 Table 2.20.3.15 (PDF p. 80, printed 57), every row.
#[test]
fn dryer_demand_factors_follow_table_2_20_3_15() {
    use heda_core::tables::dryer_demand_factor as f;
    for (dryers, percent) in [
        (1.0, 100.0),
        (4.0, 100.0),
        (5.0, 85.0),
        (6.0, 75.0),
        (7.0, 65.0),
        (8.0, 60.0),
        (9.0, 55.0),
        (10.0, 50.0),
        (11.0, 47.0),
        (12.0, 46.0),
        (23.0, 35.0),
        (24.0, 34.5),
        (42.0, 25.5),
        // "43 and over | 75%" as printed (confirmed on a 200 dpi render), an apparent erratum.
        (43.0, 75.0),
        (100.0, 75.0),
    ] {
        assert!(
            (f(dryers) * 100.0 - percent).abs() < 1e-9,
            "{dryers} dryers"
        );
    }
}

/// PEC 2017 Table 2.20.3.5 (PDF p. 79, printed 56): first 10 kVA at 100 %, the rest 50 %.
#[test]
fn non_dwelling_receptacles_follow_table_2_20_3_5() {
    use heda_core::tables::receptacle_demand;
    assert_eq!(receptacle_demand(8000.0), 8000.0);
    assert_eq!(receptacle_demand(10_000.0), 10_000.0);
    // App. D Ex. D20 (PDF p. 1085, printed 1059): 80 × 180 = 14 400 VA → 12 200 VA.
    assert_eq!(receptacle_demand(14_400.0), 12_200.0);
}

/// PEC 2017 Table 2.20.3.16 (PDF p. 81, printed 58), Column C and its Notes 1-3.
#[test]
fn cooking_appliances_follow_table_2_20_3_16() {
    use heda_core::tables::{cooking_column_c_kw as c, CookingTally};
    for (n, kw) in [
        (1.0, 8.0),
        (2.0, 11.0),
        (5.0, 20.0),
        (10.0, 25.0),
        (25.0, 40.0),
        (26.0, 41.0),
        (40.0, 55.0),
        (41.0, 55.75),
        (61.0, 70.75),
    ] {
        assert_eq!(c(n), kw, "{n} appliances");
    }
    // App. D Ex. D3 (PDF p. 1073, printed 1047): one 8 kW range at 80 % (Column B, Note 3)
    // = 6400 VA, less than Column C's 8 kW.
    assert_eq!(CookingTally::of(1.0, 8000.0).demand(), 6400.0);
    // Column A: one 3 kW appliance at 80 %; with a 6 kW one in Column B, each column on its
    // own count (Note 3): 2400 + 4800.
    let mixed = CookingTally::of(1.0, 3000.0) + CookingTally::of(1.0, 6000.0);
    assert_eq!(mixed.demand(), 7200.0);
    // Note 1: three 16 kW ranges, 4 kW over 12 kW: Column C 14 kW × 1.20 = 16.8 kW.
    assert!((CookingTally::of(3.0, 16_000.0).demand() - 16_800.0).abs() < 1e-6);
    // Note 2: 10 kW (counted 12) and 15.6 kW: average 13.8 kW, 1.8 → 2 kW: 11 kW × 1.10.
    let unequal = CookingTally::of(1.0, 10_000.0) + CookingTally::of(1.0, 15_600.0);
    assert!((unequal.demand() - 12_100.0).abs() < 1e-6);
    // Ten 9 kW ranges (over 8¾ kW): Column C only, 25 kW.
    assert_eq!(CookingTally::of(10.0, 9000.0).demand(), 25_000.0);
    // Over 27 kW or 1¾ kW and less: not in the table.
    assert_eq!(CookingTally::of(1.0, 28_000.0).demand(), 0.0);
    assert_eq!(CookingTally::of(1.0, 1750.0).demand(), 0.0);
}

#[test]
fn the_feeder_takes_the_appliance_demand_factors() {
    // Dryers, fastened-in-place appliances and cooking appliances take their factors in a
    // dwelling unit only (PDF 80), here next to 100 m² of dwelling lighting, 2400 VA,
    // under Table 2.20.3.3's first 3000 VA.
    let dwelling = |load: Value| {
        let unit = lighting("L", "P", "dwelling", 100.0, false);
        feeder_va(vec![unit, load]) - 2400.0
    };
    // D3's range: 8000 VA at 6400 VA on the feeder.
    let range = appliance("R", "P", "lighting_load", 1.0, 8000.0, Some("cooking"));
    assert!((dwelling(range) - 6400.0).abs() < 1e-6);
    // Five 5000 VA dryers: 25 000 VA at 85 %. A dryer under 5000 VA counts 5000 (2.20.3.15).
    let dryers = appliance("D", "P", "convenience_outlet", 5.0, 4000.0, Some("dryer"));
    assert!((dwelling(dryers) - 21_250.0).abs() < 1e-6);
    // Four fastened-in-place appliances at 75 % (2.20.3.14); three stay at 100 %.
    let four = appliance("F", "P", "lighting_load", 4.0, 1000.0, Some("fixed"));
    assert!((dwelling(four) - 3000.0).abs() < 1e-6);
    let three = appliance("F", "P", "lighting_load", 3.0, 1000.0, Some("fixed"));
    assert!((dwelling(three) - 3000.0).abs() < 1e-6);
}

#[test]
fn dryer_and_fixed_appliance_factors_apply_in_dwellings_only() {
    // PEC 2017 2.20.3.14 ("in a one-family, two-family, or multifamily dwelling") and
    // 2.20.3.15 ("household electric clothes dryers in a dwelling unit(s)"), PDF 80, printed
    // 57. An office: 150 m² of lighting at 16 VA/m² (2400 VA) and four 1000 VA fixed
    // appliances stay at 100 %, 6400 VA; the same next to dwelling lighting, 5400 VA.
    let fixed = || appliance("F", "P", "lighting_load", 4.0, 1000.0, Some("fixed"));
    let office = lighting("L", "P", "offices", 150.0, false);
    assert!((feeder_va(vec![office, fixed()]) - 6400.0).abs() < 1e-6);
    let home = lighting("L", "P", "dwelling", 100.0, false);
    assert!((feeder_va(vec![home, fixed()]) - 5400.0).abs() < 1e-6);
    // Five 5000 VA dryers in a laundromat stay at 25 000 VA.
    let dryers = appliance("D", "P", "convenience_outlet", 5.0, 5000.0, Some("dryer"));
    assert!((feeder_va(vec![dryers]) - 25_000.0).abs() < 1e-6);
    // A hotel is not a dwelling unit (PDF 29: a dwelling unit needs cooking facilities;
    // Table 2.20.2.3's hotel row is for premises "without provision for cooking"): its
    // fixed appliances and dryers stay at 100 %. 100 m² of hotel lighting at 16 VA/m² is
    // 1600 VA, taken at 100 % (no Table 2.20.3.3 row for hotels in heda).
    let hotel = lighting("L", "P", "hotels", 100.0, false);
    assert!((feeder_va(vec![hotel.clone(), fixed()]) - 5600.0).abs() < 1e-6);
    let hotel_dryers = appliance("D", "P", "convenience_outlet", 5.0, 5000.0, Some("dryer"));
    assert!((feeder_va(vec![hotel, hotel_dryers]) - 26_600.0).abs() < 1e-6);
}

/// PEC 2017 Table 2.20.3.16 (PDF 80-81, printed 57-58) is for dwelling units; its Note 5
/// also permits household cooking appliances in instructional programs, which heda does
/// not model, so a range elsewhere counts at its nameplate (Table 2.20.3.17's single
/// unit), 125 % only where the row is continuous.
#[test]
fn cooking_demand_applies_in_dwelling_units_only() {
    // An office: 150 m² of lighting at 16 VA/m² (2400 VA) and a 12 kW range at nameplate,
    // noncontinuous 14 400 VA; continuous, 2400 + 1.25 × 12 000 = 17 400 VA.
    let office = lighting("L", "P", "offices", 150.0, false);
    let range = appliance("R", "P", "lighting_load", 1.0, 12_000.0, Some("cooking"));
    assert!((feeder_va(vec![office.clone(), range.clone()]) - 14_400.0).abs() < 1e-6);
    let mut continuous = range.clone();
    continuous["load_data"]["continuous"] = json!(true);
    assert!((feeder_va(vec![office, continuous]) - 17_400.0).abs() < 1e-6);
    // A school takes no Table 2.20.3.16 either (Note 5 permits, does not require).
    let school = lighting("L", "P", "schools", 100.0, false);
    let range = appliance("R", "P", "lighting_load", 1.0, 8000.0, Some("cooking"));
    assert!((feeder_va(vec![school, range]) - 9600.0).abs() < 1e-6);
}

/// A dwelling unit is its panel with dwelling lighting and the sub-panels under it
/// (2.40.2.4(B)): a fastened-in-place appliance on a sub-panel takes 2.20.3.14's 75 % by
/// the unit above it.
#[test]
fn fixed_appliance_demand_follows_the_dwelling_unit_down_the_subtree() {
    let fixed = appliance("F", "S", "lighting_load", 4.0, 1000.0, Some("fixed"));
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 100.0, false),
        panel("S", "P"),
        fixed,
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert!((all.rows["S"].feeder_load.unwrap() * 230.0 - 3000.0).abs() < 1e-6);
    assert!((all.rows["P"].feeder_load.unwrap() * 230.0 - 5400.0).abs() < 1e-6);
}

/// A mixed panel is not a dwelling unit: a shop-house panel carrying dwelling lighting
/// (2400 VA at Table 2.20.3.3's first band) and store lighting (2400 VA) keeps its four
/// fastened-in-place appliances at 100 % (4000 VA), not 2.20.3.14's 75 % by the dwelling
/// row alone: 8800 VA on the feeder, not 7800 VA.
#[test]
fn a_mixed_panel_is_no_dwelling_unit_for_its_store_appliances() {
    let nodes = vec![
        root(),
        panel("P", "root"),
        lighting("L", "P", "dwelling", 100.0, false),
        lighting("S", "P", "stores", 150.0, false),
        appliance("F", "P", "lighting_load", 4.0, 1000.0, Some("fixed")),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert!((all.rows["P"].feeder_load.unwrap() * 230.0 - 8800.0).abs() < 1e-6);
}

/// PEC 2017 App. D Ex. D20 (PDF p. 1085-1086, printed 1059-1060), store building on 230 V
/// single phase: receptacles 14 400 VA → 12 200 VA (Table 2.20.3.5), noncontinuous; general
/// lighting 270 m² × 24 = 6480 VA, show window 6000 VA and sign 1200 VA, continuous:
/// 12 200 + 1.25 × 13 680 = 29 300 VA, 127.4 A: a 150 A device and, by 2.40.1.4(B), 50 mm²
/// Cu at 75 °C (140 A).
#[test]
fn app_d_d20_store_feeder() {
    let mut nodes = vec![root(), panel("P", "root")];
    for n in 0..4 {
        nodes.push(appliance(
            &format!("C{n}"),
            "P",
            "convenience_outlet",
            20.0,
            180.0,
            None,
        ));
    }
    nodes.push(json!({
        "id": "GL", "node_type": "load", "parent_id": "P", "circuit_number": 1,
        "conductor_sets": 1, "conductor_qty": 2,
        "load_data": { "load_type": "general_lighting", "quantity": 270, "varies": 24,
            "continuous": true, "occupancy": "stores" }
    }));
    for (id, va) in [("SW", 6000.0), ("SIGN", 1200.0)] {
        let mut load = appliance(id, "P", "lighting_load", 1.0, va, None);
        load["load_data"]["continuous"] = json!(true);
        nodes.push(load);
    }
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    assert!((all.rows["P"].feeder_load.unwrap() * 230.0 - 29_300.0).abs() < 1e-6);
    assert_eq!(all.rows["P"].at, 150.0);
    assert_eq!(all.rows["P"].conductor_size, 50.0);
}

/// PEC 2017 2.10.2.2(A)(3) (PDF p. 66, printed 43): branch-circuit conductors of a household
/// cooking appliance "shall have an ampacity not less than the rating of the branch circuit",
/// so 2.40.1.4(B)'s next rating up does not apply to them.
#[test]
fn a_cooking_appliance_circuit_carries_its_rating() {
    // 12 kW at 230 V = 52.17 A → 60 A (Table 2.40.1.6(A)). 14 mm² (55 A at 60 °C, Table
    // 3.10.2.6(B)(16), PDF p. 197) would do with the next rating up; 60 A needs 22 mm² (70 A).
    let range = appliance("R", "P", "lighting_load", 1.0, 12_000.0, Some("cooking"));
    let mut small = range.clone();
    small["id"] = json!("S");
    small["overrided_conductor_size"] = json!(14);
    let mut session = Session::default();
    let all = session
        .open(json!({}), vec![root(), panel("P", "root"), range, small])
        .unwrap();
    assert_eq!(
        (all.rows["R"].at, all.rows["R"].conductor_size),
        (60.0, 22.0)
    );
    let warning = all.rows["S"].conductor_warning.as_deref().unwrap_or("");
    assert!(warning.contains("2.10.2.2(A)(3)"), "{warning}");
}
