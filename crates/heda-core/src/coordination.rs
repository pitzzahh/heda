//! Selective coordination, PEC 2017 only. The PEC defines it (Article 1.1, "Coordination,
//! Selective": the fault localized to the circuit affected, by the devices' ratings or
//! settings, "for the full range of available overcurrents, from overload to the maximum
//! available fault current") and requires it of every overcurrent device of these
//! systems "with all supply-side overcurrent protective devices":
//!
//! - emergency systems, 7.0.6.3; and a device common to an emergency system and other
//!   loads with the next downstream device of those loads, 7.0.2.1(B)(5)(b)(ii);
//! - legally required standby systems, 7.1.4.3;
//! - critical operations power systems, 7.8.4.5;
//! - critical operations data systems, 6.45.1.27.
//!
//! The PEC gives no trip curves: 7.0.6.3, 7.1.4.3 and 7.8.4.5 have a licensed professional
//! electrical engineer or other qualified persons engaged primarily in the design,
//! installation, or maintenance of electrical systems select the coordination and document
//! it. So this lists each pair the PEC requires,
//! with the available fault current at the downstream device (what a manufacturer's
//! selectivity table is read at), and settles only what the PEC and the ratings decide:
//!
//! - the Exception of 7.0.6.3, 7.1.4.3 and 7.8.4.5: two devices in series with no load
//!   in parallel with the downstream one need not be coordinated (6.45.1.27 has none);
//! - a downstream device rated at or above its supply-side device cannot localize an
//!   overload, so that pair is not selective by the definition;
//! - otherwise the engineer's documented selection (`coordination_reference`), else the
//!   pair still needs one.

use crate::graph::Graph;
use crate::load_schedule::{load_row, LoadRow};
use crate::model::Node;
use crate::num;
use crate::short_circuit::ShortCircuitRow;
use serde::Serialize;
use std::collections::HashMap;

/// A system whose devices the PEC requires to be selectively coordinated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum System {
    Emergency,
    LegallyRequiredStandby,
    CriticalOperationsPower,
    CriticalOperationsData,
}

impl System {
    pub fn of(value: Option<&str>) -> Option<Self> {
        match value? {
            "emergency" => Some(System::Emergency),
            "legally_required_standby" => Some(System::LegallyRequiredStandby),
            "critical_operations_power" => Some(System::CriticalOperationsPower),
            "critical_operations_data" => Some(System::CriticalOperationsData),
            _ => None,
        }
    }

    /// The PEC 2017 section that requires the coordination.
    pub fn section(self) -> &'static str {
        match self {
            System::Emergency => "7.0.6.3",
            System::LegallyRequiredStandby => "7.1.4.3",
            System::CriticalOperationsPower => "7.8.4.5",
            System::CriticalOperationsData => "6.45.1.27",
        }
    }

    /// Whether the section has the series Exception (6.45.1.27 has none).
    fn series_exception(self) -> bool {
        self != System::CriticalOperationsData
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Status {
    /// The Exception: in series with nothing in parallel with the downstream device.
    Exempt,
    /// The downstream device is rated at or above the supply-side one.
    NotSelective,
    /// The engineer's documented selection.
    Documented { reference: String },
    /// Required, and not yet documented.
    NeedsDocumentation,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Trip rating (AT) and frame (AF); `None` where heda sizes none (a fire pump's
    /// or an X-ray circuit's breaker, awaiting the engineer's rating), never a
    /// printed 0.
    pub at: Option<f64>,
    pub af: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pair {
    pub system: System,
    pub section: &'static str,
    pub upstream: Device,
    pub downstream: Device,
    /// Available fault current at the downstream device's line terminals (A), from the short circuit study.
    pub available_fault_current: Option<f64>,
    pub status: Status,
}

/// Every pair of overcurrent devices the PEC requires to be selectively coordinated, each
/// device of a listed system with each supply-side device up to the supply, nearest first.
pub fn coordination(
    graph: &Graph,
    rows: &mut HashMap<String, LoadRow>,
    faults: &[ShortCircuitRow],
) -> Vec<Pair> {
    let Some(root) = graph.root() else {
        return Vec::new();
    };
    // At each device's line terminals (1.10.1.9): every breaker, a panel's included, sits
    // where its conductors receive their supply (2.40.2.1), on the bus above, as the
    // short-circuit study checks it.
    let fault_at: HashMap<&str, f64> = faults
        .iter()
        .filter_map(|row| Some((row.id.as_str(), row.supply_fault_current?)))
        .collect();
    let mut pairs = Vec::new();
    for node in graph.preorder(root) {
        let Some(system) = system_of(graph, node) else {
            // 7.0.2.1(B)(5)(b)(ii): the device common to an emergency system and other loads
            // is selectively coordinated with the next downstream device of those loads.
            // One in a listed system already pairs with it below.
            let common =
                parent(graph, node).filter(|p| p.node_type == "panel" && feeds_emergency(graph, p));
            if let Some(panel) = common.filter(|_| !feeds_emergency(graph, node)) {
                let upstream = device(graph, panel, rows);
                let downstream = device(graph, node, rows);
                pairs.push(Pair {
                    system: System::Emergency,
                    section: "7.0.2.1(B)(5)(b)(ii)",
                    status: status(node, &upstream, &downstream, false),
                    upstream,
                    downstream,
                    available_fault_current: fault_at.get(node.id.as_str()).copied(),
                });
            }
            continue;
        };
        let downstream = device(graph, node, rows);
        // The supply-side devices: the main of each panel above, up to the supply.
        let mut fed = node;
        while let Some(panel) = parent(graph, fed).filter(|p| p.node_type == "panel") {
            let upstream = device(graph, panel, rows);
            let exempt = system.series_exception() && in_series(graph, panel, node);
            let status = status(node, &upstream, &downstream, exempt);
            pairs.push(Pair {
                system,
                section: system.section(),
                upstream,
                downstream: downstream.clone(),
                available_fault_current: fault_at.get(node.id.as_str()).copied(),
                status,
            });
            fed = panel;
        }
    }
    pairs
}

/// The Exception when `exempt`; else not selective when `downstream` is rated at or above
/// `upstream` (both ratings known); else `node`'s documented selection, or none yet.
fn status(node: &Node, upstream: &Device, downstream: &Device, exempt: bool) -> Status {
    let not_selective = matches!(
        (downstream.at, upstream.at),
        (Some(downstream), Some(upstream)) if downstream >= upstream
    );
    if exempt {
        Status::Exempt
    } else if not_selective {
        Status::NotSelective
    } else {
        match node
            .coordination_reference
            .as_deref()
            .map(str::trim)
            .filter(|r| !r.is_empty())
        {
            Some(reference) => Status::Documented {
                reference: reference.to_string(),
            },
            None => Status::NeedsDocumentation,
        }
    }
}

/// Whether `node` is, or feeds, a panel marked as an emergency system.
fn feeds_emergency(graph: &Graph, node: &Node) -> bool {
    let is_emergency = |n: &Node| {
        System::of(n.panel_data.as_ref().and_then(|p| p.system.as_deref()))
            == Some(System::Emergency)
    };
    is_emergency(node) || graph.preorder(node).into_iter().any(is_emergency)
}

fn parent<'g>(graph: &'g Graph, node: &Node) -> Option<&'g Node> {
    graph.get(node.parent_id.as_deref()?)
}

/// The listed system a circuit belongs to: its own (a panel's) or the nearest panel's above,
/// except that anything below a critical operations data panel stays under 6.45.1.27, which
/// has no series Exception, whatever a panel between them is marked.
fn system_of(graph: &Graph, node: &Node) -> Option<System> {
    let mut nearest = None;
    let mut current = Some(node);
    while let Some(n) = current {
        let system = System::of(n.panel_data.as_ref().and_then(|p| p.system.as_deref()));
        if system == Some(System::CriticalOperationsData) {
            return system;
        }
        nearest = nearest.or(system);
        current = parent(graph, n);
    }
    nearest
}

/// Whether `node` is the only load on `panel`'s device: every panel from `panel` down to
/// `node` feeds just the next one, so nothing is connected in parallel with it.
fn in_series(graph: &Graph, panel: &Node, node: &Node) -> bool {
    let mut current = node;
    while let Some(up) = parent(graph, current) {
        if graph.children(&up.id).count() != 1 {
            return false;
        }
        if up.id == panel.id {
            return true;
        }
        current = up;
    }
    false
}

fn device(graph: &Graph, node: &Node, rows: &mut HashMap<String, LoadRow>) -> Device {
    let row = load_row(graph, node, rows);
    Device {
        id: node.id.clone(),
        name: node
            .schedule_name()
            .unwrap_or_else(|| row.load_description.clone()),
        at: num::positive(Some(row.at)),
        af: num::positive(Some(row.ampere_frames)),
    }
}
