//! Voltage drop of every run, ported from `walkVoltageDrops` in
//! `src/lib/db/queries/voltage-drop-core.ts`.

use crate::graph::Graph;
use crate::load_schedule::{load_row_cow, LoadMemo, LoadRow};
use crate::num;
use crate::sizing::{SQRT_3, WYE_LINE_VOLTAGE, WYE_PHASE_VOLTAGE};
use crate::tables::{effective_z_at, Conduit};
use serde::Serialize;
use std::collections::HashMap;

/// What the engine adds to a node's load row for its voltage-drop row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoltageDropRow {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    /// The drops are `None` (JSON null) where a run's length or size is unknown.
    pub actual_z: Option<f64>,
    pub voltage_per_segment: Option<f64>,
    pub voltage_at_end_circuit: Option<f64>,
    pub voltage_at_receiving_end: Option<f64>,
    pub percent_voltage_drop: Option<f64>,
    pub from_node_name: String,
    pub to_node_name: String,
    /// The breaker rating when the circuit is set to use it as its current.
    pub current: f64,
    /// Absent when the run has no length entered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// Where the drop passes the 3 % / 5 % that 2.10.2.2(A) FPN No. 4 and 2.15.1.2(A)(1)
    /// FPN No. 2 recommend: notes, not violations.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// One row per node in preorder (each node, then its subtree).
pub fn voltage_drops(graph: &Graph, memo: &mut LoadMemo) -> Vec<VoltageDropRow> {
    let Some(root) = graph.root() else {
        return Vec::new();
    };
    // Drop at the end of each node's run, as a fraction of that run's nominal voltage,
    // so a 230 V branch can continue from a 400 V feeder: the runs known so far, and the
    // first run above (or at) the node with no drop to add, which leaves its total unknown.
    let mut end_fraction: HashMap<&str, (f64, Option<String>)> = HashMap::new();
    let mut rows = Vec::new();
    for node in graph.preorder(root) {
        let computed = load_row_cow(graph, node, memo);
        let parent = node.parent_id.as_deref().and_then(|id| graph.get(id));
        // Parents come first in preorder; the root adds nothing.
        let (parent_end_fraction, parent_unknown) = node
            .parent_id
            .as_deref()
            .and_then(|id| end_fraction.get(id).cloned())
            .unwrap_or((0.0, None));
        // PEC 2017 App. D Ex. D15: VD = k·I·Z, k = 1.732 for three-phase (line to line:
        // 400 V on wye, 230 V on delta) and 2 for single-phase (230 V), over the
        // circuit's own nominal voltage. Z by default is Table 10.1.1.9's effective Z at
        // 0.85 PF (Note 2; 250 mm² in steel 0.050 Ω per 305 m), or Note 2's formula at the
        // circuit's power factor; D15's own |R + jXL| (0.0561) is reached only through the
        // Z override.
        let is_three_phase = computed.phase == crate::phases::ALL_PHASES;
        let nominal_voltage = computed.voltage;
        let k = if is_three_phase { SQRT_3 } else { 2.0 };
        let conductor_size =
            num::positive(node.overrided_conductor_size).unwrap_or(computed.conductor_size);
        let length =
            num::positive(crate::sizing::overridden(node.overrided_length).or(node.length));
        let z = crate::sizing::overridden(node.overrided_z).or_else(|| {
            effective_z_at(
                conductor_size,
                Conduit::of(node.conduit_type.as_deref()),
                node.power_factor,
            )
        });
        // Ohms of this run: Table 10.1.1.9 gives Ω per 305 m. D15 carries it unrounded
        // into VD (with its overridden 0.0561 Ω: 1.732 × 295 A × 0.0561 × 15.2 / 305 =
        // 1.428 V); 0.0001 Ω is display only.
        // Parallel sets (3.10.2.1(H)) each carry an equal share, so the run is Z / sets,
        // as in the short-circuit study.
        let sets = num::positive(node.conductor_sets).unwrap_or(1.0);
        let run_z = length.zip(z).map(|(length, z)| length * z / 305.0 / sets);
        let actual_z = run_z.map(|run_z| num::round(run_z, 4));
        // The switch puts the breaker rating in the current column; the drop runs on what it shows.
        // A breaker of 0 (none sized or entered: a fire pump's, an X-ray circuit's) has
        // no rating to switch to: the load current stands, never a 0 A / 0 V drop.
        let at_switch = node.is_at_used_as_currents_value == Some(true) && computed.at > 0.0;
        let current = if at_switch {
            computed.at
        } else {
            computed.current
        };
        // A 400Y/230 V feeder's segment: the higher of the balanced √3 drop and the
        // worst phase's line-to-neutral drop, the return current in the neutral
        // included (an unbalanced wye feeder's neutral drop is not in the √3 term).
        let drop_volts = run_z.map(|run_z| {
            if is_three_phase && nominal_voltage == WYE_LINE_VOLTAGE && !at_switch {
                let balanced = computed.balanced_current.unwrap_or(current);
                let balanced_fraction = SQRT_3 * balanced * run_z / nominal_voltage;
                let phase_fraction = wye_worst_phase_fraction(&computed, run_z).unwrap_or(0.0);
                nominal_voltage * balanced_fraction.max(phase_fraction)
            } else {
                k * current * run_z
            }
        });
        let voltage_per_segment = drop_volts.map(|v| num::round(v, 4));
        // A run with no length or listed size has no drop to add: the total below it is
        // unknown, never the known part shown as the whole. A length of 0 m (or less) is
        // no run, so it counts as a length not set.
        let unknown = parent_unknown.or_else(|| {
            let run = Some(to_node_name(node))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "an unnamed run".into());
            if length.is_none() {
                Some(format!("the length of {run} is not set"))
            } else {
                z.is_none().then(|| format!("{run} has no listed size"))
            }
        });
        let known_end = num::round(
            parent_end_fraction * nominal_voltage
                + voltage_per_segment.map_or(0.0, num::finite_or_zero),
            4,
        );
        let voltage_at_end_circuit = unknown.is_none().then_some(known_end);
        let voltage_at_receiving_end = voltage_at_end_circuit.map(|end| nominal_voltage - end);
        let percent_voltage_drop = voltage_at_receiving_end
            .map(|receiving| num::round((1.0 - receiving / nominal_voltage) * 100.0, 4));
        // What is known is a floor of the total, so past 5 % it is said all the same.
        let mut notes = recommendation_notes(
            node,
            voltage_per_segment.map(|v| v / nominal_voltage * 100.0),
            known_end / nominal_voltage * 100.0,
        );
        if let Some(reason) = &unknown {
            notes.push(format!("Total drop unknown: {reason}"));
        }
        end_fraction.insert(&node.id, (known_end / nominal_voltage, unknown));
        rows.push(VoltageDropRow {
            id: node.id.clone(),
            z,
            actual_z,
            voltage_per_segment,
            voltage_at_end_circuit,
            voltage_at_receiving_end,
            percent_voltage_drop,
            from_node_name: from_node_name(parent),
            to_node_name: to_node_name(node),
            current,
            length,
            notes,
        });
    }
    rows
}

/// The worst phase's line-to-neutral drop of a 400Y/230 V feeder as a fraction of
/// 230 V: each phase current (its VA ÷ 230 V) drops on its phase conductor and the
/// neutral current, their phasor sum 120° apart, drops on the neutral, all at this
/// run's Z. `None` where the row carries no per-phase VA (a load, balanced anyway).
fn wye_worst_phase_fraction(computed: &LoadRow, run_z: f64) -> Option<f64> {
    let phase_va = computed.phase_va?;
    let half_sqrt3 = SQRT_3 / 2.0;
    let dirs = [(1.0, 0.0), (-0.5, -half_sqrt3), (-0.5, half_sqrt3)];
    let currents = [phase_va.A, phase_va.B, phase_va.C].map(|va| va / WYE_PHASE_VOLTAGE);
    let neutral = currents
        .iter()
        .zip(dirs)
        .fold((0.0, 0.0), |n, (i, d)| (n.0 + i * d.0, n.1 + i * d.1));
    let worst = currents
        .iter()
        .zip(dirs)
        .map(|(i, d)| f64::hypot(i * d.0 + neutral.0, i * d.1 + neutral.1) * run_z)
        .fold(0.0, f64::max);
    Some(worst / WYE_PHASE_VOLTAGE)
}

/// PEC 2017 2.10.2.2(A) FPN No. 4 (branch circuits, PDF p. 65) and 2.15.1.2(A)(1) FPN No. 2
/// (feeders, PDF p. 74): a run sized for no more than 3 % drop, and no more than 5 % on
/// feeders and branch circuits together to the farthest outlet, gives reasonable efficiency.
fn recommendation_notes(
    node: &crate::model::Node,
    segment_percent: Option<f64>,
    total_percent: f64,
) -> Vec<String> {
    let (run, fpn) = if node.node_type == "panel" {
        ("Feeder", "2.15.1.2(A)(1) FPN No. 2")
    } else {
        ("Branch circuit", "2.10.2.2(A) FPN No. 4")
    };
    let mut notes = Vec::new();
    if segment_percent.is_some_and(|p| p > 3.0) {
        notes.push(format!("{run} drop over 3 % ({fpn})"));
    }
    if total_percent > 5.0 {
        notes.push(format!("Total drop over 5 % ({fpn})"));
    }
    notes
}

/// The supplying node's name: the root's distribution unit, else the panel's name.
pub fn from_node_name(parent: Option<&crate::model::Node>) -> String {
    let unit = parent
        .and_then(|p| p.highest_unit_form.as_ref())
        .and_then(|h| h.distribution_unit.as_deref());
    let panel = parent
        .and_then(|p| p.panel_data.as_ref())
        .and_then(|d| d.name.as_deref());
    num::text(unit)
        .or(num::text(panel))
        .unwrap_or("")
        .to_owned()
}

/// The node's own name: a panel's name, else the load's description.
pub fn to_node_name(node: &crate::model::Node) -> String {
    let panel = node.panel_data.as_ref().and_then(|d| d.name.as_deref());
    let load = node
        .load_data
        .as_ref()
        .and_then(|d| d.load_description.as_deref());
    num::text(panel)
        .or(num::text(load))
        .unwrap_or("")
        .to_owned()
}
