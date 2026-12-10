//! The PEC 2017 choices the app reads once at startup (`catalog`).

use heda_core::dispatch::dispatch;
use heda_core::session::Session;
use serde_json::{json, Value};

fn catalog() -> Value {
    dispatch(&mut Session::default(), "catalog", json!({})).unwrap()
}

fn amps(table: &Value, hp: &str) -> Option<f64> {
    table
        .as_array()?
        .iter()
        .find(|row| row[0] == hp)
        .and_then(|row| row[1].as_f64())
}

/// PEC 2017 Table 4.30.14.2, 230 V column.
#[test]
fn single_phase_motor_full_load_currents() {
    let table = &catalog()["motor_flc"]["one_phase_230"];
    assert_eq!(amps(table, "1/6"), Some(2.2));
    assert_eq!(amps(table, "1"), Some(8.0));
    assert_eq!(amps(table, "7 1/2"), Some(40.0));
    assert_eq!(amps(table, "10"), Some(50.0));
    assert_eq!(table.as_array().unwrap().len(), 12);
}

/// PEC 2017 Table 4.30.14.4, induction motors, 230 V and 400 V columns.
#[test]
fn three_phase_motor_full_load_currents() {
    let catalog = catalog();
    let at_230 = &catalog["motor_flc"]["three_phase_230"];
    let at_400 = &catalog["motor_flc"]["three_phase_400"];
    for (hp, v230, v400) in [
        ("1/2", 2.2, Some(1.3)),
        ("1 1/2", 6.0, Some(3.3)),
        ("10", 28.0, Some(18.0)),
        ("25", 68.0, Some(44.0)),
        ("100", 248.0, Some(165.0)),
        // The 400 V column prints a dash for 450 HP.
        ("450", 1030.0, None),
        ("500", 1180.0, Some(786.0)),
    ] {
        assert_eq!(amps(at_230, hp), Some(v230), "{hp} HP at 230 V");
        assert_eq!(amps(at_400, hp), v400, "{hp} HP at 400 V");
    }
}

#[test]
fn override_steps_ascend_through_the_pec_tables() {
    let catalog = catalog();
    let list = |key: &str| -> Vec<f64> {
        catalog[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect()
    };
    // Table 2.40.1.6(A).
    let breakers = list("breaker_ratings");
    assert_eq!(
        (breakers[0], breakers[breakers.len() - 1], breakers.len()),
        (15.0, 6000.0, 37)
    );
    // Table 3.10.2.6(B)(16): 2.0 to 500 mm².
    let conductors = list("conductor_sizes");
    assert_eq!(
        (conductors[0], conductors[20], conductors.len()),
        (2.0, 500.0, 21)
    );
    // Table 2.50.6.13: 2.0 to 400 mm², ascending.
    assert_eq!(
        list("egc_sizes"),
        [
            2.0, 3.5, 5.5, 8.0, 14.0, 22.0, 30.0, 38.0, 50.0, 60.0, 80.0, 100.0, 125.0, 175.0,
            200.0, 250.0, 375.0, 400.0
        ]
    );
    // Table 10.1.1.4 trade sizes.
    assert_eq!(
        list("conduit_sizes"),
        [15.0, 20.0, 25.0, 32.0, 40.0, 50.0, 65.0, 80.0, 90.0, 100.0, 130.0, 150.0]
    );
    for steps in [breakers, conductors] {
        assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    }
}

/// The three-phase motor types the load form offers: Table 4.30.4.2's rows (PDF p.379) and
/// the design letters of 1.10.1.15(C)(1)(a)(4) (PDF p.45), and footnote 3's low-speed
/// synchronous motor (200 %); the first, untyped, is the default.
#[test]
fn motor_types_follow_table_4_30_4_2() {
    let catalog = catalog();
    let values: Vec<&str> = catalog["motor_types"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| choice["value"].as_str().unwrap())
        .collect();
    assert_eq!(
        values,
        [
            "squirrel_cage",
            "design_b",
            "design_b_energy_efficient",
            "design_c",
            "design_d",
            "wound_rotor",
            "low_speed_synchronous"
        ]
    );
    assert!(catalog["motor_types"][5]["label"]
        .as_str()
        .is_some_and(|label| label.contains("150 %")));
    assert!(catalog["motor_types"][6]["label"]
        .as_str()
        .is_some_and(|label| label.contains("450 rpm") && label.contains("200 %")));
}

/// PEC 2017 Table 2.20.2.3 (rendered PDF p. 77), unit loads in VA/m².
#[test]
fn occupancies_follow_table_2_20_2_3() {
    let catalog = catalog();
    let rows: Vec<(&str, f64)> = catalog["occupancies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["value"].as_str().unwrap(),
                row["unit_load"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("armories", 8.0),
            ("banks", 28.0),
            ("barber_shops", 24.0),
            ("churches", 8.0),
            ("clubs", 16.0),
            ("courtrooms", 16.0),
            ("dwelling", 24.0),
            ("commercial_garages", 4.0),
            ("hospitals", 16.0),
            ("hotels", 16.0),
            ("industrial_loft", 16.0),
            ("lodge_rooms", 12.0),
            ("offices", 28.0),
            ("restaurants", 16.0),
            ("schools", 24.0),
            ("stores", 24.0),
            ("warehouses", 2.0),
            ("assembly_halls", 8.0),
            ("halls", 4.0),
            ("storage_spaces", 2.0),
        ]
    );
}

/// Equipment its own article sizes (PEC 2017 4.40.3.2, 6.20.2.3, 6.95.1.4, 4.60.1.8, 6.30.2,
/// 6.60.1.6): the stored values, each label citing its clause, the motors flagged.
#[test]
fn equipment_choices_cite_their_articles() {
    let catalog = catalog();
    let choices = catalog["equipment"].as_array().unwrap();
    let pick = |value: &str| choices.iter().find(|c| c["value"] == value).unwrap();
    for (value, clause, motor) in [
        ("hermetic_compressor", "4.40.3.2", true),
        ("elevator", "6.20.2.3", true),
        ("fire_pump", "6.95.1.4", true),
        ("capacitor", "4.60.1.8", false),
        ("welder", "6.30.2", false),
        ("xray", "6.60.1.6", false),
    ] {
        assert!(
            pick(value)["label"].as_str().unwrap().contains(clause),
            "{value}"
        );
        assert_eq!(pick(value)["motor"], motor, "{value}");
    }
    assert_eq!(choices.len(), 6);
}

/// PEC 2017 Table 4.30.14.4 footnote 1 (PDF p. 395): the synchronous column × 1.1 at 90 %
/// and × 1.25 at 80 % power factor; 80 %, the most current, is the default.
#[test]
fn synchronous_power_factors_scale_the_table_4_30_14_4_column() {
    let catalog = catalog();
    let choices = catalog["synchronous_power_factors"].as_array().unwrap();
    let values: Vec<f64> = choices
        .iter()
        .map(|c| c["value"].as_f64().unwrap())
        .collect();
    assert_eq!(values, [0.8, 0.9, 1.0]);
    for (choice, flc_25, flc_200) in [(0, 66.25, 500.0), (1, 58.3, 440.0), (2, 53.0, 400.0)] {
        let table = &choices[choice]["flc_230"];
        assert_eq!(amps(table, "25"), Some(flc_25));
        assert_eq!(amps(table, "200"), Some(flc_200));
        assert_eq!(table.as_array().unwrap().len(), 10);
    }
}
