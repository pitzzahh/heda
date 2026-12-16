//! Arc-flash hazard analysis, PEC 2017 1.3.2.1(F)(6) (PDF p. 41, printed 18): "to determine
//! the required personal protective equipment (PPE) in other than dwelling place", with the
//! PPE of Appendix H. Its FPN No. 3 names IEEE Std 1584-2002 for the method, so incident
//! energy comes from that guide's empirical model, low voltage only (heda's 230 V and 400 V).
//!
//! heda has no copy of IEEE 1584-2002. Every coefficient below was read in at least two
//! published reproductions of it, cited by these keys:
//! - [ABB]: C. Inshaw, R. A. Wilson, "Arc Flash Hazard Analysis and Mitigation", Western
//!   Protective Relay Conference 2004 (ABB), eqs. 3-10 and Table 1.
//! - [Cadick]: J. Cadick et al., Electrical Safety Handbook, 3rd ed., McGraw-Hill, 2006,
//!   eqs. 1.7, 1.14-1.16, 3.7-3.12 and Table 3.19.
//! - [Phillips]: J. Phillips, Brainfiller Guide for Arc-Flash Hazard Calculations based on
//!   IEEE 1584-2002, 2012: equations, Table 1, worksheets and worked example.
//! - [Lackovic]: V. Lackovic, Arc Flash Calculation Methods, CED Engineering course E04-033:
//!   model range, Table 2, the 5.0 J/cm² boundary energy.
//! - [PCIC]: ABB, "Arc Flash Hazard Mitigation Techniques in Practice" (PCIC white paper),
//!   eqs. 9-15, model range, 455 mm typical working distance.
//! - [Phillips forum]: J. Phillips (author of [Phillips]), Arc Flash Forum, 6 June 2012,
//!   <https://brainfiller.com/arcflashforum/viewtopic.php?t=2271>: "IEEE 1584 (2002) ... 18
//!   inches for low voltage distribution equipment, 24 inches for low voltage power equipment
//!   i.e. LV switchgear", 455 mm and 610 mm (no table number given).
//! - [1584 p. 6]: IEEE 1584-2002 p. 6, quoted on the Arc Flash Forum, 3 March 2009,
//!   <https://brainfiller.com/arcflashforum/viewtopic.php?f=8&t=357>: "Equipment below 240 V
//!   need not be considered unless it involves at least one 125 kVA or larger low impedance
//!   transformer in its immediate power supply"; [ABB] p. 5 states the same study limits.
//!
//! Everything in this module is IEEE 1584-2002, not a PEC clause, except the Appendix H
//! categories and PPE.
//!
//! The engine has the bolted fault current (`short_circuit`) and the system voltage; the
//! engineer gives what it cannot know: the clearing time of the device protecting the
//! equipment, read from the manufacturer's trip curve at the arcing current, and the
//! equipment class.

use crate::graph::Graph;
use crate::load_schedule::{load_row_cow, LoadMemo};
use crate::model::{occupancies, phases, Node};
use crate::num;
use crate::phases::is_three_phase_circuit;
use crate::short_circuit::ShortCircuitRow;
use crate::sizing::WYE_LINE_VOLTAGE;
use crate::tables::ARC_FLASH_PPE_CATEGORIES;
use serde::Serialize;
use std::collections::HashMap;

/// The 0.208-1 kV equipment classes of IEEE 1584-2002 that heda's equipment falls in:
/// [ABB] Table 1, [Cadick] Table 3.19, [Phillips] Table 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    /// "MCC and panels": panelboards, the default.
    Panel,
    /// "Switchgear": switchboards.
    Switchgear,
}

impl Equipment {
    pub fn of(value: Option<&str>) -> Self {
        match value {
            Some("switchgear") => Equipment::Switchgear,
            _ => Equipment::Panel,
        }
    }

    /// Typical gap between conductors, mm: 25 for MCCs and panels, 32 for switchgear.
    pub fn gap_mm(self) -> f64 {
        match self {
            Equipment::Panel => 25.0,
            Equipment::Switchgear => 32.0,
        }
    }

    /// Distance exponent x: 1.641 for MCCs and panels, 1.473 for switchgear.
    pub fn distance_exponent(self) -> f64 {
        match self {
            Equipment::Panel => 1.641,
            Equipment::Switchgear => 1.473,
        }
    }

    /// Typical working distance, mm (IEEE 1584-2002's typical distances as its reproductions
    /// quote them, non-PEC; heda has not seen which table holds them): 455 (18 in) for
    /// low-voltage MCCs and panelboards ([PCIC]; [Phillips forum]), 610 (24 in) for
    /// low-voltage switchgear ([Phillips forum]; IEEE 1584-2018 keeps 609.6 mm).
    pub fn working_distance_mm(self) -> f64 {
        match self {
            Equipment::Panel => 455.0,
            Equipment::Switchgear => 610.0,
        }
    }
}

/// Arcing current below 1 kV, kA, arc in a box (enclosed equipment, K = -0.097):
/// lg Ia = K + 0.662 lg Ibf + 0.0966 V + 0.000526 G + 0.5588 V lg Ibf - 0.00304 G lg Ibf,
/// Ibf in kA, V in kV, G in mm ([ABB] eq. 3, [Cadick] eq. 1.7, [Phillips], [PCIC] eq. 9).
pub fn arcing_current_ka(bolted_ka: f64, kv: f64, equipment: Equipment) -> f64 {
    let lg_ibf = bolted_ka.log10();
    let gap = equipment.gap_mm();
    let lg_ia = -0.097 + 0.662 * lg_ibf + 0.0966 * kv + 0.000526 * gap + 0.5588 * kv * lg_ibf
        - 0.00304 * gap * lg_ibf;
    10f64.powf(lg_ia)
}

/// Incident energy normalized to 0.2 s and 610 mm, cal/cm²:
/// lg En = K1 + K2 + 1.081 lg Ia + 0.0011 G, K1 = -0.555 for an arc in a box, K2 = -0.113 grounded or 0 ungrounded
/// ([ABB] eq. 6, [Cadick] eq. 3.10 (En in cal/cm²), [Phillips] Worksheet A).
pub fn normalized_incident_energy(arcing_ka: f64, grounded: bool, equipment: Equipment) -> f64 {
    let k2 = if grounded { -0.113 } else { 0.0 };
    10f64.powf(-0.555 + k2 + 1.081 * arcing_ka.log10() + 0.0011 * equipment.gap_mm())
}

/// Cf = 1.5 at or below 1 kV ([ABB], [Cadick], [PCIC], [Phillips]).
const CF: f64 = 1.5;

/// Incident energy at `distance_mm` after `seconds` of arcing, cal/cm²:
/// E = Cf En (t / 0.2) (610 / D)^x ([ABB] eq. 8, [Cadick] eq. 3.12 with kCJ = 1).
pub fn incident_energy(
    normalized: f64,
    seconds: f64,
    distance_mm: f64,
    equipment: Equipment,
) -> f64 {
    CF * normalized * (seconds / 0.2) * (610.0 / distance_mm).powf(equipment.distance_exponent())
}

/// The arc-flash boundary, mm, where the energy falls to EB = 5.0 J/cm² (1.2 cal/cm², the
/// onset of a second-degree burn): DB = [4.184 Cf En (t / 0.2) (610^x / EB)]^(1/x)
/// ([ABB] eq. 10, [Lackovic] eq. 5, [Phillips] boundary worksheet).
pub fn boundary_mm(normalized: f64, seconds: f64, equipment: Equipment) -> f64 {
    let x = equipment.distance_exponent();
    (4.184 * CF * normalized * (seconds / 0.2) * 610f64.powf(x) / 5.0).powf(1.0 / x)
}

/// The PEC 2017 Appendix H hazard risk category of an incident energy in cal/cm²; none
/// above 100 cal/cm², where the table ends.
pub fn category(energy: f64) -> Option<u8> {
    ARC_FLASH_PPE_CATEGORIES
        .iter()
        .find(|(_, upper, _, _)| energy <= *upper)
        .map(|(category, ..)| *category)
}

/// The Appendix H minimum PPE rating and clothing of a category; above 100 cal/cm² the table
/// gives none.
pub fn ppe(category: Option<u8>) -> String {
    let row = category.and_then(|c| ARC_FLASH_PPE_CATEGORIES.iter().find(|(n, ..)| *n == c));
    match row {
        Some((_, _, Some(rating), clothing)) => {
            format!("{} cal/cm²: {clothing}", num::display(*rating))
        }
        Some((_, _, None, clothing)) => (*clothing).to_string(),
        None => "Above 100 cal/cm², no PPE in Appendix H".to_string(),
    }
}

/// IEEE 1584-2002's range for bolted fault current, 0.7 to 106 kA ([Cadick], [PCIC],
/// [Lackovic]).
const BOLTED_RANGE_KA: (f64, f64) = (0.7, 106.0);

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Status {
    /// Energy at the working distance (cal/cm²), the boundary (mm) and the Appendix H
    /// category, none above 100 cal/cm².
    Computed {
        incident_energy: f64,
        boundary_mm: f64,
        category: Option<u8>,
    },
    /// The engineer has not entered the device's clearing time: no guess.
    ClearingTimeNotSet,
    /// No utility and transformer data, so no fault current.
    NoFaultCurrent,
    /// IEEE 1584-2002 covers three-phase faults only.
    SinglePhase,
    /// IEEE 1584-2002 (non-PEC; [1584 p. 6], [ABB]): equipment below 240 V need not be
    /// considered unless fed by a transformer of 125 kVA or more. heda's 230 V systems fall
    /// under it; a project with no transformer rating is taken as under 125 kVA.
    #[serde(rename = "below_240_v")]
    Below240VUnder125Kva,
    /// The bolted fault current is outside the model's 0.7-106 kA.
    OutsideRange,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub equipment: Equipment,
    pub working_distance_mm: f64,
    /// Nominal system voltage, V.
    pub voltage: f64,
    /// Bolted three-phase fault current at the equipment's bus, A.
    pub bolted_fault_current: Option<f64>,
    /// Arcing current, A; the trip curve is read at it and at 85 % of it.
    pub arcing_current: Option<f64>,
    /// The protecting device's clearing time, s.
    pub clearing_time: Option<f64>,
    /// Its trip rating (AT).
    pub at: f64,
    pub status: Status,
    /// Appendix H PPE once computed (`ppe`).
    pub ppe: Option<String>,
    /// Service equipment of 1200 A or more, which 1.10.1.17(B) labels.
    pub service_label: bool,
    /// For that label: the available fault current at the service device's line side, A.
    pub service_fault_current: Option<f64>,
}

/// One row per panel, in tree order, at its bus: the fault there is cleared by the panel's
/// own device (its main, or the feeder breaker that protects it).
pub fn arc_flash(graph: &Graph, rows: &mut LoadMemo, faults: &[ShortCircuitRow]) -> Vec<Row> {
    let Some(root) = graph.root() else {
        return Vec::new();
    };
    let form = root.highest_unit_form.as_ref();
    let system = form.and_then(|f| f.phase.as_deref());
    let transformer_kva = form.and_then(|f| num::positive(f.transformer_kva));
    let is_service = form.and_then(|f| f.is_service) != Some(false);
    let mut fault_by_id: HashMap<&str, &ShortCircuitRow> = HashMap::new();
    for row in faults {
        fault_by_id.entry(row.id.as_str()).or_insert(row);
    }
    let fault = |id: &str| fault_by_id.get(id).copied();
    graph
        .preorder(root)
        .into_iter()
        .filter(|node| node.node_type == "panel")
        .map(|node| {
            let equipment = Equipment::of(node.arc_flash_equipment.as_deref());
            let wye = system == Some(phases::THREE_PHASE_WYE);
            let voltage = if wye { WYE_LINE_VOLTAGE } else { 230.0 };
            // The bolted three-phase fault, not the printed bus value (on 400Y the
            // larger line-to-ground fault): IEEE 1584-2002 is three-phase only.
            let bolted = fault(&node.id).and_then(|row| row.bolted_fault_current);
            let clearing_time = num::positive(node.arc_flash_clearing_time);
            let three_phase = system != Some(phases::ONE_PHASE) && is_three_phase_circuit(node);
            let small = voltage < 240.0 && transformer_kva.is_none_or(|kva| kva < 125.0);
            let in_range =
                |a: &f64| (BOLTED_RANGE_KA.0..=BOLTED_RANGE_KA.1).contains(&(a / 1000.0));
            let arcing_ka = bolted
                .filter(|a| three_phase && !small && in_range(a))
                .map(|a| arcing_current_ka(a / 1000.0, voltage / 1000.0, equipment));
            let status = match (bolted, arcing_ka, clearing_time) {
                _ if !three_phase => Status::SinglePhase,
                (None, ..) => Status::NoFaultCurrent,
                _ if small => Status::Below240VUnder125Kva,
                (_, None, _) => Status::OutsideRange,
                (_, Some(_), None) => Status::ClearingTimeNotSet,
                (_, Some(ia), Some(t)) => {
                    // heda's 400Y/230 V is solidly grounded; a delta one is taken ungrounded
                    // (K2 = 0), the larger energy.
                    let en = normalized_incident_energy(ia, wye, equipment);
                    // One time per device: the longer of the curve read at Ia and at 0.85 Ia,
                    // applied to Ia, is at least IEEE 1584's larger energy of the two.
                    let energy = incident_energy(en, t, equipment.working_distance_mm(), equipment);
                    Status::Computed {
                        incident_energy: energy,
                        boundary_mm: boundary_mm(en, t, equipment),
                        category: category(energy),
                    }
                }
            };
            let row = load_row_cow(graph, node, rows);
            let service = is_service && node.parent_id.as_deref() == Some(root.id.as_str());
            Row {
                id: node.id.clone(),
                name: node
                    .schedule_name()
                    .unwrap_or_else(|| row.load_description.clone()),
                equipment,
                working_distance_mm: equipment.working_distance_mm(),
                voltage,
                bolted_fault_current: bolted,
                arcing_current: arcing_ka.map(|ka| ka * 1000.0),
                clearing_time,
                at: row.at,
                ppe: match status {
                    Status::Computed { category, .. } => Some(ppe(category)),
                    _ => None,
                },
                status,
                // 1.10.1.17(B) "service equipment rated 1200 amps or more": the equipment's
                // rating, its frame or its trip setting, whichever is the larger.
                service_label: service && row.at.max(row.ampere_frames) >= 1200.0,
                service_fault_current: fault(&node.id)
                    .and_then(|r| r.supply_fault_current)
                    .filter(|_| service),
            }
        })
        .collect()
}

/// Whether the project is dwelling units only, which 1.3.2.1(F)(6) FPN No. 1 leaves out:
/// every general lighting load in the dwelling occupancy, on a single-phase supply.
// shortcut: heda cannot tell one dwelling from a multifamily building's service, which FPN 1
// keeps in; a three-phase dwelling project keeps the analysis for that reason.
pub fn dwelling_only(graph: &Graph) -> bool {
    let Some(root) = graph.root() else {
        return false;
    };
    let single_phase = root
        .highest_unit_form
        .as_ref()
        .and_then(|f| f.phase.as_deref())
        .is_none_or(|p| p == phases::ONE_PHASE);
    if !single_phase {
        return false;
    }
    let mut occupancies = graph
        .preorder_iter(root)
        .filter(|node| node.load_type() == Some(crate::model::load_types::GENERAL_LIGHTING))
        .map(|node: &Node| node.load_data.as_ref().and_then(|d| d.occupancy.as_deref()))
        .peekable();
    occupancies.peek().is_some() && occupancies.all(|o| o == Some(occupancies::DWELLING))
}
