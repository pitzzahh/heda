//! What the exported schedules of loads list beside the load rows (PEC 2017 1.3.2.1(E),
//! PDF p. 40-41): each motor's items, the outlet counts of each circuit and a three-phase
//! panel's line currents. The sheet set and the Excel export both print them.

use crate::graph::Graph;
use crate::load_schedule::LoadRow;
use crate::model::load_types::{
    CONVENIENCE_OUTLET, LIGHTING_LOAD, ONE_P_MOTOR_HORSE_POWER, ONE_P_MOTOR_RATED_CURRENT,
    THREE_P_MOTOR_HORSE_POWER,
};
use crate::model::motor_types::*;
use crate::model::Node;
use crate::num;
use crate::phases::{self, LineCurrent, Supply};
use crate::tables;
use std::collections::{HashMap, HashSet};

/// One motor circuit's items of 1.3.2.1(E)(1) and (G)(2).
#[derive(Debug, Clone, PartialEq)]
pub struct MotorItems {
    /// (E)(1)(b) type of motor.
    pub motor_type: &'static str,
    /// (E)(1)(c) horsepower rating, when the motor was picked by horsepower.
    pub horsepower: Option<String>,
    /// (E)(1)(g) number of phases.
    pub phases: u8,
    /// (E)(1)(e) full-load current of one motor, A.
    pub flc: f64,
    /// (G)(2)(c) locked-rotor current, A: Table 4.30.14.5(A)/(B) by horsepower, which
    /// lists no single-phase motor under 1/2 HP and only Design B, C and D polyphase motors.
    pub lrc: Option<f64>,
}

/// The motor items of `node`, when it is a motor.
pub fn motor_items(graph: &Graph, node: &Node) -> Option<MotorItems> {
    let load_type = node.load_type()?;
    let data = node.load_data.as_ref()?;
    let one_phase = match load_type {
        ONE_P_MOTOR_HORSE_POWER | ONE_P_MOTOR_RATED_CURRENT => true,
        _ if crate::sizing::is_motor(Some(load_type)) => false,
        _ => return None,
    };
    let parent = node.parent_id.as_deref().and_then(|id| graph.get(id));
    let supply = phases::supply_of(parent);
    let delta = supply == Supply::Delta;
    let flc = crate::load_schedule::synchronous_flc(node, supply)
        .flatten()
        .or_else(|| num::stored(data.varies.as_ref()))
        .unwrap_or(0.0);
    let flc_table: &[(&str, f64)] = if one_phase {
        &tables::ONE_PHASE_MOTOR_FLC_230V
    } else if delta {
        &tables::THREE_PHASE_MOTOR_FLC_230V
    } else {
        &tables::THREE_PHASE_MOTOR_FLC_400V
    };
    // The horsepower as picked; older files kept only the full-load current the picker
    // stored, which maps back through the same Table 4.30.14.2 / 4.30.14.4 column.
    let horsepower = matches!(
        load_type,
        ONE_P_MOTOR_HORSE_POWER | THREE_P_MOTOR_HORSE_POWER
    )
    .then(|| {
        data.horsepower.clone().or_else(|| {
            flc_table
                .iter()
                .find(|(_, amps)| Some(*amps) == num::stored(data.varies.as_ref()))
                .map(|(hp, _)| hp.to_string())
        })
    })
    .flatten();
    let motor_type = data.motor_type.as_deref();
    let lrc = horsepower.as_deref().and_then(|hp| {
        if one_phase {
            tables::ONE_PHASE_MOTOR_LRC_230V
                .iter()
                .find(|(h, _)| *h == hp)
                .map(|(_, amps)| *amps)
        } else if matches!(motor_type, Some(DESIGN_B | DESIGN_C | DESIGN_D)) {
            tables::THREE_PHASE_MOTOR_LRC
                .iter()
                .find(|(h, ..)| *h == hp)
                .and_then(|&(_, v230, v400)| if delta { Some(v230) } else { v400 })
        } else {
            None
        }
    });
    Some(MotorItems {
        motor_type: if one_phase {
            "Single-phase AC"
        } else {
            match motor_type {
                Some(DESIGN_B) => "Design B",
                Some(DESIGN_B_ENERGY_EFFICIENT) => "Design B energy-efficient",
                Some(DESIGN_C) => "Design C",
                Some(DESIGN_D) => "Design D",
                Some(WOUND_ROTOR) => "Wound-rotor",
                Some(LOW_SPEED_SYNCHRONOUS) => "Synchronous, low-speed",
                _ => "Squirrel cage",
            }
        },
        horsepower,
        phases: if one_phase { 1 } else { 3 },
        flc,
        lrc,
    })
}

/// (E)(2)(c) lighting outlets and (e) receptacle outlets of a circuit: the quantity of a
/// lighting or convenience outlet load. heda keeps no switch count ((E)(2)(d)).
pub fn outlets(node: &Node) -> (Option<f64>, Option<f64>) {
    let quantity = node.load_data.as_ref().and_then(|d| d.quantity);
    match node.load_type() {
        Some(LIGHTING_LOAD) => (quantity, None),
        Some(CONVENIENCE_OUTLET) => (None, quantity),
        _ => (None, None),
    }
}

/// (E)(3)(e) a three-phase panel's full-load line currents, to 0.01 A: each phase's VA at
/// 230 V on 3P-Y, where the line current is the phase current; the delta line currents.
pub fn line_currents(row: &LoadRow) -> Option<LineCurrent> {
    row.line_current.or_else(|| {
        let p = row.phase_va?;
        let line = |va: f64| num::round(phases::single_phase_current(va), 2);
        Some(LineCurrent {
            A: line(p.A),
            B: line(p.B),
            C: line(p.C),
        })
    })
}

/// "A 12.50 A, B 10.00 A, C 8.25 A", as the schedules print the line currents.
pub fn line_currents_text(lines: LineCurrent) -> String {
    format!("A {:.2} A, B {:.2} A, C {:.2} A", lines.A, lines.B, lines.C)
}

/// What heda does not size, with the clause each is sized by: the general note of the
/// sheet set and the workbook. Compressors, capacitors, elevators, welders and nonlinear
/// neutrals it sizes (equipment kinds, the panel's nonlinear-loads box).
pub const NOT_COVERED: &str = "Not sized by heda; size by the clause named: mobile-home and RV parks (PEC 2017 5.50.3.2, 5.51.6.3); health care wiring methods (5.17; metal raceway in patient care spaces, 5.17.2.4(A)); hazardous locations (5.0 to 5.16); fire pump feeders and their locked-rotor sizing (6.95.1.4); X-ray equipment (6.60.1.6); grounding electrode conductor reductions by electrode type (2.50.3.17(A) to (C)), heda giving the full Table 2.50.3.17 size; elevator selective coordination (6.20.7.2); fire pump feeder-source transformers (6.95.1.3(C)); health care life-safety branch coordination under Article 7.0 (5.17.3.2).";

/// The caveat on a wiring note that names PVC conduit.
pub const PVC_CAVEAT: &str = "PVC conduit is not for health care patient care spaces (metal raceway, PEC 2017 5.17.2.4(A)) or hazardous locations (5.0 to 5.16).";

/// A load row's warnings and notes, in the order the app shows them: conductor,
/// breaker, load; a note follows its warning, numbered under the exported table alike.
pub fn warnings(row: &LoadRow) -> impl Iterator<Item = &str> {
    [
        &row.conductor_warning,
        &row.conductor_note,
        &row.breaker_warning,
        &row.breaker_note,
        &row.load_warning,
    ]
    .into_iter()
    .filter_map(|warning| warning.as_deref())
}

/// The numbered notes under one exported table: the warnings and voltage drop notes its
/// cells cannot show, each distinct text once, numbered in the order the rows first give it.
#[derive(Debug, Default)]
pub struct Notes {
    texts: Vec<String>,
    numbers: HashMap<String, usize>,
}

impl Notes {
    /// A row's note numbers, "1, 3", numbering the texts not seen yet; empty for none.
    pub fn refs<'a>(&mut self, texts: impl IntoIterator<Item = &'a str>) -> String {
        let mut numbers: Vec<usize> = Vec::new();
        let mut seen_numbers: HashSet<usize> = HashSet::new();
        for text in texts {
            let number = match self.numbers.get(text) {
                Some(&number) => number,
                None => {
                    self.texts.push(text.to_owned());
                    let number = self.texts.len();
                    self.numbers.insert(text.to_owned(), number);
                    number
                }
            };
            if seen_numbers.insert(number) {
                numbers.push(number);
            }
        }
        numbers
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    /// "1. text", one line a note.
    pub fn lines(&self) -> Vec<String> {
        self.texts
            .iter()
            .enumerate()
            .map(|(i, text)| format!("{}. {text}", i + 1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_number_each_text_once() {
        let mut notes = Notes::default();
        assert_eq!(notes.refs([]), "");
        assert_eq!(notes.refs(["a", "b"]), "1, 2");
        assert_eq!(notes.refs(["b", "c", "c"]), "2, 3");
        assert_eq!(notes.lines(), ["1. a", "2. b", "3. c"]);
    }
}
