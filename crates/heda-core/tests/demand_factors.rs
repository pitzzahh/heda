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
    // 250 m² × 24 = 6000 VA at 100 %: 26.09 A → 30 A. Table 2.20.3.3 would give
    // 3000 + 3000 × 35 % = 4050 VA → 20 A.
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
