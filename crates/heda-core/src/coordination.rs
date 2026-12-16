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
use crate::load_schedule::{load_row_cow, LoadMemo};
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
pub fn coordination(graph: &Graph, rows: &mut LoadMemo, faults: &[ShortCircuitRow]) -> Vec<Pair> {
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
    let nodes = graph.preorder(root);
    let is_emergency = |node: &Node| {
        System::of(node.panel_data.as_ref().and_then(|p| p.system.as_deref()))
            == Some(System::Emergency)
    };
    // The listed system of every node, inherited from its parent as the tree is walked,
    // and the length of the single-child chain above each node, so `in_series` is a
    // comparison instead of a tree walk for every ancestor pair.
    let mut systems: HashMap<&str, Option<System>> = HashMap::new();
    systems.insert(
        root.id.as_str(),
        System::of(root.panel_data.as_ref().and_then(|p| p.system.as_deref())),
    );
    let mut single_depth: HashMap<&str, usize> = HashMap::new();
    single_depth.insert(root.id.as_str(), 0);
    for &node in &nodes {
        let own = System::of(node.panel_data.as_ref().and_then(|p| p.system.as_deref()));
        let inherited = node
            .parent_id
            .as_deref()
            .and_then(|id| systems.get(id).copied())
            .flatten();
        let system = if own == Some(System::CriticalOperationsData) {
            own
        } else if inherited == Some(System::CriticalOperationsData) {
            inherited
        } else {
            own.or(inherited)
        };
        systems.insert(node.id.as_str(), system);
        let depth = parent(graph, node)
            .filter(|p| graph.children(&p.id).nth(1).is_none())
            .map(|p| 1 + single_depth.get(p.id.as_str()).copied().unwrap_or(0))
            .unwrap_or(0);
        single_depth.insert(node.id.as_str(), depth);
    }
    // Whether each node is, or feeds, a panel marked as an emergency system, computed
    // once bottom-up instead of walking the subtree for every node.
    let mut feeds_emergency: HashMap<&str, bool> = HashMap::new();
    for &node in nodes.iter().rev() {
        let feeds = is_emergency(node)
            || graph.children(&node.id).any(|child| {
                feeds_emergency
                    .get(child.id.as_str())
                    .copied()
                    .unwrap_or(false)
            });
        feeds_emergency.insert(node.id.as_str(), feeds);
    }
    let root_feeds = is_emergency(root)
        || graph.children(&root.id).any(|child| {
            feeds_emergency
                .get(child.id.as_str())
                .copied()
                .unwrap_or(false)
        });
    feeds_emergency.insert(root.id.as_str(), root_feeds);

    let mut pairs = Vec::new();
    // Each node's device built once: an upstream panel would otherwise be rebuilt
    // (row clone + name) for every downstream pair that names it.
    let mut devices: HashMap<&str, Device> = HashMap::new();
    for &node in &nodes {
        let Some(system) = systems.get(node.id.as_str()).copied().flatten() else {
            // 7.0.2.1(B)(5)(b)(ii): the device common to an emergency system and other loads
            // is selectively coordinated with the next downstream device of those loads.
            // One in a listed system already pairs with it below.
            let common = parent(graph, node).filter(|p| {
                p.node_type == "panel"
                    && feeds_emergency.get(p.id.as_str()).copied().unwrap_or(false)
            });
            let feeds = feeds_emergency
                .get(node.id.as_str())
                .copied()
                .unwrap_or(false);
            if let Some(panel) = common.filter(|_| !feeds) {
                let upstream = device_cached(graph, panel, rows, &mut devices);
                let downstream = device_cached(graph, node, rows, &mut devices);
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
        let downstream = device_cached(graph, node, rows, &mut devices);
        // The supply-side devices: the main of each panel above, up to the supply.
        let mut fed = node;
        let mut steps = 1usize;
        let single = single_depth.get(node.id.as_str()).copied().unwrap_or(0);
        while let Some(panel) = parent(graph, fed).filter(|p| p.node_type == "panel") {
            let upstream = device_cached(graph, panel, rows, &mut devices);
            let exempt = system.series_exception() && steps <= single;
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
            steps += 1;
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

fn parent<'g>(graph: &'g Graph, node: &Node) -> Option<&'g Node> {
    graph.get(node.parent_id.as_deref()?)
}

fn device_cached<'g>(
    graph: &'g Graph,
    node: &'g Node,
    rows: &mut LoadMemo,
    cache: &mut HashMap<&'g str, Device>,
) -> Device {
    if let Some(device) = cache.get(node.id.as_str()) {
        return device.clone();
    }
    let device = device(graph, node, rows);
    cache.insert(node.id.as_str(), device.clone());
    device
}

fn device(graph: &Graph, node: &Node, rows: &mut LoadMemo) -> Device {
    let row = load_row_cow(graph, node, rows);
    Device {
        id: node.id.clone(),
        name: node
            .schedule_name()
            .unwrap_or_else(|| row.load_description.clone()),
        at: num::positive(Some(row.at)),
        af: num::positive(Some(row.ampere_frames)),
    }
}
