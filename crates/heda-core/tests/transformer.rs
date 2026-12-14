//! The service transformer against PEC 2017 Table 4.50.1.3(B) (p. 385), primary and
//! secondary protection: the secondary device is at most 125 % of the rated secondary
//! current from 9 A up, else 167 %, and by Note 2 that caps the total of the service mains.

use heda_core::model::phases::*;
use heda_core::session::Session;
use heda_core::sizing::{rated_current, transformer_secondary_ocpd};
use serde_json::json;

#[test]
fn rated_secondary_current_follows_the_supply() {
    // 150 kVA ÷ (400 V × 1.732) = 216.5 A; 50 kVA ÷ 230 V = 217.4 A.
    let wye = rated_current(150.0, Some(THREE_PHASE_WYE)).unwrap();
    assert!((wye - 216.51).abs() < 0.01);
    let one = rated_current(50.0, Some(ONE_PHASE)).unwrap();
    assert!((one - 217.39).abs() < 0.01);
    let delta = rated_current(75.0, Some(THREE_PHASE_DELTA)).unwrap();
    assert!((delta - 188.27).abs() < 0.01);
    assert_eq!(rated_current(75.0, None), None);
}

#[test]
fn secondary_protection_is_125_percent_taken_down_to_a_standard_rating() {
    // 216.5 A × 125 % = 270.6 A: 250 A, not the next higher 300 A (Note 1 is primary
    // only; the secondary cell cites Note 3, which allows no next-higher rating).
    assert_eq!(transformer_secondary_ocpd(216.51, false), Some(250.0));
    // 160 A × 125 % = 200 A exactly.
    assert_eq!(transformer_secondary_ocpd(160.0, false), Some(200.0));
    // Under 9 A it is 167 %: 8.99 A × 1.67 = 15.0 A.
    assert_eq!(transformer_secondary_ocpd(8.99, false), Some(15.0));
}

/// PEC 2017 Table 4.50.1.3(A) (PDF p. 408, printed 385): a transformer with a primary over
/// 1000 V protects its secondary of 1000 V or less at 125 %, and Note 1 permits the next
/// higher standard rating.
#[test]
fn over_1000_v_primary_takes_the_next_higher_rating_table_4_50_1_3_a() {
    // 150 kVA, 400Y/230 V: 216.5 A × 125 % = 270.6 A. (A) allows 300 A; (B) caps at 250 A.
    let current = rated_current(150.0, Some(THREE_PHASE_WYE)).unwrap();
    assert_eq!(transformer_secondary_ocpd(current, true), Some(300.0));
    assert_eq!(transformer_secondary_ocpd(current, false), Some(250.0));
    // 160 A × 125 % = 200 A, a standard rating: 200 A either way.
    assert_eq!(transformer_secondary_ocpd(160.0, true), Some(200.0));
    // Small: 5 A × 125 % = 6.25 A, the next fuse is 10 A.
    assert_eq!(transformer_secondary_ocpd(5.0, true), Some(10.0));
}

/// Under 15 A only fuses come that small: PEC 2017 2.40.1.6(A) adds fuse ratings of 1, 3,
/// 6 and 10 A to Table 2.40.1.6(A), so a small secondary still has its limit.
#[test]
fn a_small_secondary_takes_the_fuse_only_ratings() {
    // 5 A × 167 % = 8.35 A: a 6 A fuse. 1 A × 167 % = 1.67 A: 1 A. 0.5 A: none.
    assert_eq!(transformer_secondary_ocpd(5.0, false), Some(6.0));
    assert_eq!(transformer_secondary_ocpd(1.0, false), Some(1.0));
    assert_eq!(transformer_secondary_ocpd(0.5, false), None);
}

#[test]
fn the_riser_flags_a_transformer_too_small_for_its_load() {
    // 25 kVA one-phase: 108.7 A, secondary at most 125 A (135.9 A taken down). The panel
    // carries 30 kVA of lighting and a main above 125 A.
    let loads = (1..=10).map(|n| {
        json!({ "id": format!("L{n}"), "node_type": "load", "parent_id": "LP", "circuit_number": n,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 3000 } })
    });
    let mut nodes = vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form":
            { "distribution_unit": "Service", "phase": "one_phase", "transformer_kva": 25 } }),
        json!({ "id": "LP", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "panel_data": { "name": "LP", "phase": "one_phase", "ambient_temperature": 30 } }),
    ];
    nodes.extend(loads);
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).unwrap();
    assert_eq!(computed.rows["LP"].va, 30000.0);
    assert!(computed.rows["LP"].at > 125.0);
    let layout = session.riser("root").unwrap();
    assert_eq!(
        layout.boxes[0].lines[2..4],
        ["Load: 30 kVA, OVER", "Secondary OCPD ≤ 125 A, OVER"]
    );
}

#[test]
fn a_load_wired_on_the_supply_counts_toward_the_transformer() {
    // 25 kVA one-phase, secondary at most 125 A. A 20 kVA panel alone fits; a 10 kVA load
    // wired straight on the supply makes 30 kVA, and its breaker adds to the mains.
    let loads = (1..=5).map(|n| {
        json!({ "id": format!("L{n}"), "node_type": "load", "parent_id": "LP", "circuit_number": n,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 4000 } })
    });
    let mut nodes = vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form":
            { "distribution_unit": "Service", "phase": "one_phase", "transformer_kva": 25 } }),
        json!({ "id": "LP", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "panel_data": { "name": "LP", "phase": "one_phase", "ambient_temperature": 30 } }),
        json!({ "id": "D", "node_type": "load", "parent_id": "root", "circuit_number": 2,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 10000 } }),
    ];
    nodes.extend(loads);
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).unwrap();
    assert_eq!(computed.rows["LP"].va, 20000.0);
    assert_eq!(computed.rows["D"].va, 10000.0);
    assert!(computed.rows["LP"].at + computed.rows["D"].at > 125.0);
    let layout = session.riser("root").unwrap();
    assert_eq!(
        layout.boxes[0].lines[2..4],
        ["Load: 30 kVA, OVER", "Secondary OCPD ≤ 125 A, OVER"]
    );
}

#[test]
fn the_transformer_load_adds_25_percent_of_the_largest_motor_2_20_3_11() {
    // Article 2.20 calculates motor loads by 4.30.2.4 (2.20.3.11): 125 % of the largest
    // motor plus the rest. LP: a 20 A motor (230 × 20 = 4600 VA) and 3000 VA of lighting;
    // on the supply, a 10 A motor (2300 VA). 9900 VA + 25 % × 4600 = 11 050 VA, over 10 kVA.
    let motor = |id: &str, parent: &str, circuit: u32, amps: u32| {
        json!({ "id": id, "node_type": "load", "parent_id": parent, "circuit_number": circuit,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "one_phase_motor_rated_current", "quantity": 1, "varies": amps } })
    };
    let nodes = vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form":
            { "distribution_unit": "Service", "phase": "one_phase", "transformer_kva": 10 } }),
        json!({ "id": "LP", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "panel_data": { "name": "LP", "phase": "one_phase", "ambient_temperature": 30 } }),
        motor("M1", "LP", 1, 20),
        json!({ "id": "L", "node_type": "load", "parent_id": "LP", "circuit_number": 2,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 3000 } }),
        motor("M2", "root", 2, 10),
    ];
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).unwrap();
    assert_eq!(computed.rows["LP"].va + computed.rows["M2"].va, 9900.0);
    let layout = session.riser("root").unwrap();
    assert_eq!(layout.boxes[0].lines[2], "Load: 11.05 kVA, OVER");
}

#[test]
fn the_riser_reads_table_4_50_1_3_a_for_an_over_1000_v_primary() {
    // 25 kVA one-phase: 108.7 A × 125 % = 135.9 A, so 150 A by Table 4.50.1.3(A) Note 1
    // (125 A by (B), the default for a transformer without the field).
    let mut session = Session::default();
    session
        .open(
            json!({}),
            vec![
                json!({ "id": "root", "node_type": "root", "highest_unit_form":
                { "distribution_unit": "Service", "phase": "one_phase", "transformer_kva": 25,
                  "transformer_primary_over_1000_v": true } }),
            ],
        )
        .unwrap();
    let layout = session.riser("root").unwrap();
    assert!(layout.boxes[0]
        .lines
        .contains(&"Secondary OCPD ≤ 150 A".to_string()));
}

/// PEC 2017 7.2.1.4(B) (the standby generator) and the service transformer carry the load
/// Article 2.20 calculates, its demand factors included (Table 2.20.3.3 on general lighting),
/// not the connected VA, and without 2.15.1.2(A)(1)'s 125 % for continuous loads.
#[test]
fn sources_carry_the_demand_applied_calculated_load() {
    // 10 000 m² of warehouse at 2 VA/m², continuous: 20 kVA connected; Table 2.20.3.3,
    // first 12 500 VA at 100 % and the rest at 50 %: 12 500 + 3750 = 16 250 VA.
    let nodes = vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form":
            { "distribution_unit": "Service", "phase": "one_phase", "transformer_kva": 18,
              "generator_kva": 18, "standby_panels": ["LP"] } }),
        json!({ "id": "LP", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "panel_data": { "name": "LP", "phase": "one_phase", "ambient_temperature": 30 } }),
        json!({ "id": "W", "node_type": "load", "parent_id": "LP", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2,
            "load_data": { "load_type": "general_lighting", "quantity": 10000, "varies": 2,
                "continuous": true, "occupancy": "warehouses" } }),
    ];
    let mut session = Session::default();
    let computed = session.open(json!({}), nodes).unwrap();
    assert_eq!(computed.rows["LP"].va, 20_000.0);
    let lines = &session.riser("root").unwrap().boxes[0].lines;
    assert!(lines.contains(&"Load: 16.25 kVA".to_string()), "{lines:?}");
    assert!(
        lines.contains(&"Standby load: 16.25 kVA".to_string()),
        "{lines:?}"
    );
}

/// PEC 2017 2.40.2.1(C) (PDF p. 111, printed 88): "The provisions of 2.40.1.4(B) shall not
/// be permitted for transformer secondary conductors." A supply that is not the service but
/// has a transformer is a premises transformer, so the conductors it feeds carry their
/// breaker's rating.
#[test]
fn transformer_secondary_conductors_take_no_next_rating_up_2_40_2_1_c() {
    // 12 kW at 230 V = 52.17 A → 60 A (Table 2.40.1.6(A)). With the next rating up, 14 mm²
    // (55 A at 60 °C, Table 3.10.2.6(B)(16)); on its 60 A rating, 22 mm² (70 A).
    let sizes = |form: serde_json::Value| {
        let nodes = vec![
            json!({ "id": "root", "node_type": "root", "highest_unit_form": form }),
            json!({ "id": "P", "node_type": "panel", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 2,
                "panel_data": { "name": "P", "phase": "one_phase", "ambient_temperature": 30 } }),
            json!({ "id": "L", "node_type": "load", "parent_id": "P", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 2,
                "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 12000,
                    "continuous": false } }),
            json!({ "id": "D", "node_type": "load", "parent_id": "root", "circuit_number": 2,
                "conductor_sets": 1, "conductor_qty": 2,
                "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 12000,
                    "continuous": false } }),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), nodes).unwrap();
        let row = |id: &str| (all.rows[id].at, all.rows[id].conductor_size);
        (row("P"), row("L"), row("D"))
    };
    // A premises transformer: P's feeder and D's circuit are its secondary conductors; L's
    // circuit is past P's main and keeps the next rating up.
    assert_eq!(
        sizes(json!({ "phase": ONE_PHASE, "is_service": false, "transformer_kva": 75 })),
        ((60.0, 22.0), (60.0, 14.0), (60.0, 22.0))
    );
    // Without a transformer, the next rating up stands.
    assert_eq!(
        sizes(json!({ "phase": ONE_PHASE, "is_service": false })),
        ((60.0, 14.0), (60.0, 14.0), (60.0, 14.0))
    );
}

#[test]
fn a_smaller_transformer_secondary_conductor_is_flagged_2_40_2_1_c() {
    // The same 60 A circuit on an engineer's 14 mm² (55 A): 2.40.1.4(B) would allow it,
    // 2.40.2.1(C) does not.
    let nodes = vec![
        json!({ "id": "root", "node_type": "root", "highest_unit_form":
            { "phase": ONE_PHASE, "is_service": false, "transformer_kva": 75 } }),
        json!({ "id": "D", "node_type": "load", "parent_id": "root", "circuit_number": 1,
            "conductor_sets": 1, "conductor_qty": 2, "overrided_conductor_size": 14,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 12000,
                "continuous": false } }),
    ];
    let mut session = Session::default();
    let all = session.open(json!({}), nodes).unwrap();
    let warning = all.rows["D"].conductor_warning.as_deref().unwrap_or("");
    assert!(warning.contains("2.40.2.1(C)"), "{warning}");
}
