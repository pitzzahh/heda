//! What a schedule cell shows, shared by every export (the sheet set PDF, the Excel
//! workbook and the riser), so they cannot drift apart.

use crate::load_schedule::LoadRow;
use crate::model::phases;
use crate::num;
use crate::phases::{ALL_PHASES, PAIRS, PHASES};
use crate::riser::phase_label;
use crate::sizing::{Conduit, Egc};

/// A cell's content: a number, a fixed text ("-", "error", a conduit note, ""), or
/// nothing for a value that is not a finite number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shown {
    Empty,
    Number(f64),
    Text(&'static str),
}

impl Shown {
    /// An engine number: NaN and infinity reach the app as JSON null, an empty cell.
    pub fn number(value: f64) -> Self {
        if value.is_finite() {
            Shown::Number(value)
        } else {
            Shown::Empty
        }
    }

    /// As printed on a sheet or in the riser.
    pub fn text(self) -> String {
        match self {
            Shown::Empty => String::new(),
            Shown::Number(value) => num::display(value),
            Shown::Text(text) => text.into(),
        }
    }
}

/// A breaker rating; 0 (none fits, split the load) shows "-", as the schedule shows it.
pub fn trip(at: f64) -> Shown {
    if at > 0.0 {
        Shown::number(at)
    } else {
        Shown::Text("-")
    }
}

/// A breaker frame; 0 (no rating entered or sized, as with a fire pump's breaker)
/// shows "-", never a printed 0 AF.
pub fn frame(af: f64) -> Shown {
    trip(af)
}

/// -1 is the engine's "none in the PEC table": a dash, as the schedule shows it.
pub fn size(value: f64) -> Shown {
    if value == -1.0 {
        Shown::Text("-")
    } else {
        Shown::number(value)
    }
}

pub fn egc(egc: Egc) -> Shown {
    match egc {
        Egc::Size(value) => size(value),
        Egc::Error => Shown::Text("error"),
    }
}

pub fn conduit(conduit: Conduit) -> Shown {
    match conduit {
        Conduit::Size(value) => size(value),
        Conduit::Text(text) => Shown::Text(text),
    }
}

/// One share of `row`'s phase VA (A, B, C) or line-pair VA (AB, BC, CA), if the engine
/// split it.
pub fn share(row: &LoadRow, label: &str) -> Option<f64> {
    split_share(row, label).filter(|v| v.is_finite())
}

/// `share` as the engine split it, finite or not.
fn split_share(row: &LoadRow, label: &str) -> Option<f64> {
    match label {
        "A" => row.phase_va.map(|p| p.A),
        "B" => row.phase_va.map(|p| p.B),
        "C" => row.phase_va.map(|p| p.C),
        "AB" => row.pair_va.map(|p| p.AB),
        "BC" => row.pair_va.map(|p| p.BC),
        "CA" => row.pair_va.map(|p| p.CA),
        _ => None,
    }
}

/// VA a circuit puts on one phase or line pair: a three-phase circuit's share (a third
/// when unsplit), a single-phase circuit's VA on its own phase, "" on the others. A VA or
/// share that is not a finite number is an empty cell, never 0 or a third of it.
pub fn phase_va(row: &LoadRow, label: &str) -> Shown {
    if row.phase == ALL_PHASES {
        Shown::number(num::round(
            split_share(row, label).unwrap_or(row.va / 3.0),
            2,
        ))
    } else if row.phase == label {
        Shown::number(row.va)
    } else {
        Shown::Text("")
    }
}

pub fn is_three_phase(panel_phase: Option<&str>) -> bool {
    matches!(
        panel_phase,
        Some(phases::THREE_PHASE_WYE | phases::THREE_PHASE_DELTA)
    )
}

/// Phases (3P-Y) or line pairs (delta) a three-phase panel lists VA under.
pub fn phase_labels(panel_phase: Option<&str>) -> &'static [&'static str] {
    match panel_phase {
        Some(phases::THREE_PHASE_DELTA) => &PAIRS,
        _ => &PHASES,
    }
}

/// The supply line of a schedule's header, e.g. "1P + E, 230V, 60Hz".
pub fn supply_description(panel_phase: Option<&str>) -> String {
    let label = phase_label(panel_phase);
    if panel_phase == Some(phases::THREE_PHASE_WYE) {
        format!("{label} + N + E, 400Y/230V, 60Hz")
    } else {
        // 1P and 3P-Δ: no neutral.
        format!("{label} + E, 230V, 60Hz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_and_empties() {
        assert_eq!(trip(0.0), Shown::Text("-"));
        assert_eq!(trip(20.0), Shown::Number(20.0));
        assert_eq!(size(-1.0), Shown::Text("-"));
        assert_eq!(size(f64::NAN), Shown::Empty);
        assert_eq!(egc(Egc::Error).text(), "error");
        assert_eq!(conduit(Conduit::Size(20.0)).text(), "20");
    }

    fn circuit(phase: &str, va: f64) -> LoadRow {
        LoadRow {
            load_description: String::new(),
            voltage: 400.0,
            phase: phase.into(),
            va,
            at: 20.0,
            current: 0.0,
            current_exact: 0.0,
            conductor_size: 3.5,
            egc_size: Egc::Size(3.5),
            conduit_size: Conduit::Size(15.0),
            ampere_frames: 20.0,
            phase_va: None,
            pair_va: None,
            line_current: None,
            balanced_current: None,
            unbalance: None,
            ampacity: None,
            phase_loads: None,
            overload: None,
            conductor_warning: None,
            conductor_note: None,
            breaker_warning: None,
            breaker_note: None,
            load_warning: None,
            min_poles: 1,
            feeder: Default::default(),
            feeder_load: None,
        }
    }

    #[test]
    fn a_non_finite_va_or_share_is_an_empty_phase_cell() {
        let mut row = circuit(ALL_PHASES, 900.0);
        assert_eq!(phase_va(&row, "A"), Shown::Number(300.0));
        row.va = f64::NAN;
        assert_eq!(phase_va(&row, "A"), Shown::Empty);
        row.va = 900.0;
        row.phase_va = Some(crate::phases::PhaseVa {
            A: f64::INFINITY,
            B: 450.0,
            C: 450.0,
        });
        assert_eq!(phase_va(&row, "A"), Shown::Empty);
        assert_eq!(phase_va(&row, "B"), Shown::Number(450.0));
        let one = circuit("A", f64::NAN);
        assert_eq!(phase_va(&one, "A"), Shown::Empty);
        assert_eq!(phase_va(&one, "B"), Shown::Text(""));
    }
}
