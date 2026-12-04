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
    let value = match label {
        "A" => row.phase_va.map(|p| p.A),
        "B" => row.phase_va.map(|p| p.B),
        "C" => row.phase_va.map(|p| p.C),
        "AB" => row.pair_va.map(|p| p.AB),
        "BC" => row.pair_va.map(|p| p.BC),
        "CA" => row.pair_va.map(|p| p.CA),
        _ => None,
    };
    value.filter(|v| v.is_finite())
}

/// VA a circuit puts on one phase or line pair: a three-phase circuit's share (a third
/// when unsplit), a single-phase circuit's VA on its own phase, "" on the others.
pub fn phase_va(row: &LoadRow, label: &str) -> Shown {
    let va = num::finite_or_zero(row.va);
    if row.phase == ALL_PHASES {
        Shown::Number(num::round(share(row, label).unwrap_or(va / 3.0), 2))
    } else if row.phase == label {
        Shown::Number(va)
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
}
