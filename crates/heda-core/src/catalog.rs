//! The PEC 2017 values the app offers as choices: override steps (breaker ratings,
//! conductor, EGC and conduit sizes) and the motor horsepower pickers. The app reads
//! them once at startup (`catalog`), so the tables live only in `tables.rs`.

use crate::model::{appliances, equipment, motor_types};
use crate::tables;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Catalog {
    /// Table 2.40.1.6(A), ascending (A).
    pub breaker_ratings: Vec<f64>,
    /// Table 3.10.2.6(B)(16), copper, ascending (mm²).
    pub conductor_sizes: Vec<f64>,
    /// Table 2.50.6.13, copper, ascending (mm²).
    pub egc_sizes: Vec<f64>,
    /// Table 10.1.1.4, ascending trade sizes (mm).
    pub conduit_sizes: Vec<f64>,
    pub motor_flc: MotorTables,
    /// A three-phase motor's types (`model::motor_types`), the default first.
    pub motor_types: Vec<Choice>,
    /// A low-speed synchronous motor's power factors (Table 4.30.14.4 footnote 1), the
    /// default (80 %) first, each with the 230 V full-load currents it gives.
    pub synchronous_power_factors: Vec<SynchronousPowerFactor>,
    /// The household appliances of Article 2.20 Part III a load may be (`model::appliances`).
    pub appliances: Vec<Choice>,
    /// The equipment its own article sizes (`model::equipment`); `motor` ones are motor loads.
    pub equipment: Vec<EquipmentChoice>,
    /// The occupancies of Table 2.20.2.3, with their unit loads (VA/m²).
    pub occupancies: Vec<Occupancy>,
    /// Whole-degree ambients (°C) up to the last row of Table 3.10.2.6(B)(2)(a).
    pub ambient_temps: Vec<f64>,
    /// Most nodes one copy may create (`edit::MAX_COPY_NODES`), so the copy dialog caps its count.
    pub max_copy_nodes: usize,
    /// The conductor insulations heda offers, with each one's Table 3.10.2.6(B)(16) rating.
    pub insulations: Vec<Insulation>,
    /// Table 10.1.1.9's own-column power factor (its Note 2).
    pub table_power_factor: f64,
    /// Over this breaker rating a 60 °C conductor (TW) is barred at the terminations
    /// (1.10.1.15(C)(1)(b); `sizing::TW_BARRED_OVER_A`).
    pub tw_barred_over_a: f64,
}

/// One conductor insulation: the stored value and label, and its temperature rating.
#[derive(Debug, Serialize)]
pub struct Insulation {
    pub value: &'static str,
    pub label: &'static str,
    pub temperature_c: u8,
}

/// The insulations heda offers, by Table 3.10.2.6(B)(16)'s type columns (`sizing::Rating::of`).
const INSULATIONS: [Insulation; 4] = [
    Insulation {
        value: "TW-Cu",
        label: "TW-Cu",
        temperature_c: 60,
    },
    Insulation {
        value: "THWN-Cu",
        label: "THWN-Cu",
        temperature_c: 75,
    },
    Insulation {
        value: "THWN-2-Cu",
        label: "THWN-2-Cu",
        temperature_c: 90,
    },
    Insulation {
        value: "THHN-Cu",
        label: "THHN-Cu",
        temperature_c: 90,
    },
];

/// Full-load currents by horsepower, as `[horsepower, amperes]` in the table's order.
#[derive(Debug, Serialize)]
pub struct MotorTables {
    /// Table 4.30.14.2, 230 V.
    pub one_phase_230: Vec<(&'static str, f64)>,
    /// Table 4.30.14.4, 230 V (delta supplies).
    pub three_phase_230: Vec<(&'static str, f64)>,
    /// Table 4.30.14.4, 400 V (400Y/230 V supplies).
    pub three_phase_400: Vec<(&'static str, f64)>,
}

/// One choice of a picker: the stored value and its label.
#[derive(Debug, Serialize)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

/// A synchronous motor's power factor and its Table 4.30.14.4 230 V full-load currents.
#[derive(Debug, Serialize)]
pub struct SynchronousPowerFactor {
    pub value: f64,
    pub label: &'static str,
    /// `[horsepower, amperes]`, the synchronous column's rows (25-200 HP).
    pub flc_230: Vec<(&'static str, f64)>,
}

/// PEC 2017 Table 4.30.14.4 footnote 1 (PDF p. 395), the default first.
const SYNCHRONOUS_LABELS: [(f64, &str); 3] = [
    (0.8, "80 % power factor: the table's current × 1.25"),
    (0.9, "90 % power factor: the table's current × 1.1"),
    (1.0, "Unity power factor: the table's current"),
];

/// One kind of equipment: the stored value, its label, and whether it is a motor load.
#[derive(Debug, Serialize)]
pub struct EquipmentChoice {
    pub value: &'static str,
    pub label: &'static str,
    pub motor: bool,
}

/// A general lighting load's occupancy and its Table 2.20.2.3 unit load.
#[derive(Debug, Serialize)]
pub struct Occupancy {
    pub value: &'static str,
    pub label: &'static str,
    pub unit_load: f64,
}

/// PEC 2017 Table 4.30.4.2 (inverse time breaker column) and 1.10.1.15(C)(1)(a)(4).
const MOTOR_TYPES: [Choice; 7] = [
    Choice {
        value: motor_types::SQUIRREL_CAGE,
        label: "Squirrel cage, or synchronous other than low-speed, no design letter: 250 %",
    },
    Choice {
        value: motor_types::DESIGN_B,
        label: "Design B: 250 %, 75 °C terminations",
    },
    Choice {
        value: motor_types::DESIGN_B_ENERGY_EFFICIENT,
        label: "Design B energy-efficient: 250 %, 75 °C terminations",
    },
    Choice {
        value: motor_types::DESIGN_C,
        label: "Design C: 250 %, 75 °C terminations",
    },
    Choice {
        value: motor_types::DESIGN_D,
        label: "Design D: 250 %, 75 °C terminations",
    },
    Choice {
        value: motor_types::WOUND_ROTOR,
        label: "Wound-rotor: 150 %",
    },
    Choice {
        value: motor_types::LOW_SPEED_SYNCHRONOUS,
        label:
            "Synchronous, low-torque low-speed (usually 450 rpm or lower), starting unloaded: 200 %",
    },
];

/// PEC 2017 2.20.3.14, 2.20.3.15 and 2.20.3.16: the feeder demand of each appliance kind.
const APPLIANCES: [Choice; 3] = [
    Choice {
        value: appliances::DRYER,
        label: "Household clothes dryer: 5000 VA at least, Table 2.20.3.15",
    },
    Choice {
        value: appliances::COOKING,
        label: "Household range or cooking appliance over 1.75 kW: Table 2.20.3.16",
    },
    Choice {
        value: appliances::FIXED,
        label: "Fastened-in-place dwelling appliance: 75 % for four or more, 2.20.3.14",
    },
];

/// Equipment its own PEC 2017 article sizes; a motor one's current is its nameplate's.
const EQUIPMENT: [EquipmentChoice; 6] = [
    EquipmentChoice {
        value: equipment::HERMETIC_COMPRESSOR,
        label: "Hermetic refrigerant motor-compressor, current = rated-load current: 4.40.3.2",
        motor: true,
    },
    EquipmentChoice {
        value: equipment::ELEVATOR,
        label: "Elevator motor, continuous rated: 6.20.2.3, Table 4.30.2.2(E)",
        motor: true,
    },
    EquipmentChoice {
        value: equipment::FIRE_PUMP,
        label: "Fire pump motor: 6.95.1.4",
        motor: true,
    },
    EquipmentChoice {
        value: equipment::CAPACITOR,
        label: "Capacitor: 4.60.1.8",
        motor: false,
    },
    EquipmentChoice {
        value: equipment::WELDER,
        label:
            "Arc welder, VA from rated primary current I1max (x volts, x 1.732 three-phase): 6.30.2",
        motor: false,
    },
    EquipmentChoice {
        value: equipment::XRAY,
        label: "X-ray equipment: 6.60.1.6",
        motor: false,
    },
];

pub fn catalog() -> Catalog {
    let mut egc_sizes: Vec<f64> = tables::AMPERE_TRIP_TO_COPPER
        .iter()
        .filter_map(|(_, size)| *size)
        .collect();
    egc_sizes.sort_by(f64::total_cmp);
    let (last_ambient, _) =
        tables::AMBIENT_CORRECTION_FACTORS[tables::AMBIENT_CORRECTION_FACTORS.len() - 1];
    Catalog {
        breaker_ratings: tables::STANDARD_AMPERE_RATINGS.to_vec(),
        conductor_sizes: tables::COPPER_AMPACITIES
            .iter()
            .map(|(size, _)| *size)
            .collect(),
        egc_sizes,
        conduit_sizes: tables::CONDUIT_FILL_AREAS.iter().map(|row| row.0).collect(),
        motor_flc: MotorTables {
            one_phase_230: tables::ONE_PHASE_MOTOR_FLC_230V.to_vec(),
            three_phase_230: tables::THREE_PHASE_MOTOR_FLC_230V.to_vec(),
            three_phase_400: tables::THREE_PHASE_MOTOR_FLC_400V.to_vec(),
        },
        motor_types: MOTOR_TYPES.into(),
        synchronous_power_factors: SYNCHRONOUS_LABELS
            .iter()
            .map(|&(value, label)| SynchronousPowerFactor {
                value,
                label,
                flc_230: tables::SYNCHRONOUS_MOTOR_FLC_230V
                    .iter()
                    .filter_map(|&(hp, _)| {
                        Some((hp, tables::synchronous_flc_230(hp, Some(value))?))
                    })
                    .collect(),
            })
            .collect(),
        appliances: APPLIANCES.into(),
        equipment: EQUIPMENT.into(),
        occupancies: tables::GENERAL_LIGHTING_UNIT_LOADS
            .iter()
            .map(|&(value, label, unit_load)| Occupancy {
                value,
                label,
                unit_load,
            })
            .collect(),
        ambient_temps: (1..=last_ambient as u8).map(f64::from).collect(),
        max_copy_nodes: crate::edit::MAX_COPY_NODES,
        insulations: INSULATIONS.into(),
        table_power_factor: tables::TABLE_POWER_FACTOR,
        tw_barred_over_a: crate::sizing::TW_BARRED_OVER_A,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambient_temps_cover_table_3_10_2_6_b_2_a_up_to_85_c() {
        // PEC 2017 Table 3.10.2.6(B)(2)(a) (p. 170) runs from "10 or less" to "81 - 85" °C.
        let temps = catalog().ambient_temps;
        assert_eq!(temps.first(), Some(&1.0));
        assert_eq!(temps.last(), Some(&85.0));
        assert_eq!(temps.len(), 85);
    }
}
