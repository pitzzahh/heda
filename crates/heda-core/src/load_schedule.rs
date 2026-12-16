//! Load-schedule rows: what the engine adds to a node, shown in its parent's load
//! schedule and, the same values, in the node's own sidebar entry and page header.

use crate::graph::Graph;
use crate::model::load_types::{
    CONVENIENCE_OUTLET, GENERAL_LIGHTING, HEATING_EQUIPMENT, THREE_P_MOTOR_HORSE_POWER,
};
use crate::model::{appliances, equipment, motor_types, occupancies, LoadData, Node, PanelData};
use crate::num;
use crate::phases::{self, CircuitTotal, LineCurrent, PairVa, PhaseVa, Supply};
use crate::sizing::{self, ConductorInput, Conduit, Egc, Rating, Sizing};
use crate::tables;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

/// What the engine adds to a node for one load-schedule row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoadRow {
    pub load_description: String,
    pub voltage: f64,
    pub phase: String,
    pub va: f64,
    pub at: f64,
    pub current: f64,
    /// The current unrounded, for a panel's total: `current` is rounded to 0.01 A for
    /// display, and summing the rounded rows drifts a panel total by a hundredth a row.
    #[serde(skip)]
    pub current_exact: f64,
    pub conductor_size: f64,
    pub egc_size: Egc,
    pub conduit_size: Conduit,
    pub ampere_frames: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_va: Option<PhaseVa>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair_va: Option<PairVa>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_current: Option<LineCurrent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balanced_current: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unbalance: Option<f64>,
    /// Allowable ampacity of the circuit's conductors, all sets (`sizing::allowable_ampacity`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ampacity: Option<f64>,
    /// On a three-phase supply, what the circuit puts on each of its phases or line
    /// pairs, in the supply's label order (`phase_loads`); `None` where it puts nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_loads: Option<[Option<f64>; 3]>,
    /// A motor's largest overload relay rating (`sizing::overload_rating`), when its
    /// nameplate current is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overload: Option<f64>,
    /// Why the circuit's conductor breaks a PEC rule: the engineer's override (computed
    /// sizes never do), or THHN in a rooftop raceway (`sizing::wet_location_error`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conductor_warning: Option<String>,
    /// What the rule asks of the conductor, by design: an elevator's 140 % conductors
    /// (6.20.2.3(A)). A note, not a breaking of a rule, so the app does not show it as one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conductor_note: Option<String>,
    /// Why the circuit's breaker breaks a PEC rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breaker_warning: Option<String>,
    /// What a rule asks of the breaker beyond heda's sizing: a fire pump feeder's
    /// locked-rotor note, a compliant compressor's or welder's percentages, the
    /// 2.40.7.8 arc-energy requirement at 1200 A. A note, not an error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breaker_note: Option<String>,
    /// Where the circuit's load is below what Article 2.20 Part II calculates it at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_warning: Option<String>,
    /// What the circuit adds to its panel's feeder load.
    /// The fewest breaker poles the circuit takes (PEC 2017 2.40.1.15), which the pole
    /// picker offers from.
    pub min_poles: u8,
    #[serde(skip)]
    pub feeder: FeederShare,
    /// A panel's feeder load, A (2.15.1.2(A)(1) with Article 2.20's demand factors and
    /// 4.30.2.4's motor load), which its main is sized on; `None` for a load.
    #[serde(skip)]
    pub feeder_load: Option<f64>,
}

/// A circuit's share of its panel's feeder load, PEC 2017 2.15.1.2(A)(1) and 4.30.2.4:
/// 125 % of its continuous and 100 % of its noncontinuous non-motor load, plus each
/// motor's full-load current. Also, line by line, the motor at or below it with the
/// highest full-load current on that line, whose extra 25 % the feeder load adds once
/// (4.30.2.4(1)), and the one with the largest branch breaker on that line, which the
/// breaker's ceiling takes in place of its full-load current (4.30.5.2(A)); usually the
/// same motor, not when a breaker is overridden. One entry per line of the panel that
/// counted them (three on a three-phase panel, the first on a single-phase one); a
/// three-phase motor is an entry on every line, its `phase` ("ABC") saying so. Passing
/// up only the single largest motor would lose the other lines' largest motors, and a
/// feeder above could come out a rating under the sub-feeder it protects.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FeederShare {
    pub va: f64,
    pub current: f64,
    pub largest_motor: [Option<Motor>; 3],
    pub largest_breaker: [Option<Motor>; 3],
    /// Whether it holds loads other than motors (4.30.5.3 rather than 4.30.5.2(A)).
    pub others: bool,
    /// A three-phase panel's share per phase (3P-Y) and line pair (delta), so the feeder
    /// above it carries its imbalance.
    pub phase_va: Option<PhaseVa>,
    pub pair_va: Option<PairVa>,
    /// The loads in it of each demand group (`DemandGroup`), at 100 %: each feeder above
    /// takes the group's demand factors on all of it together (Article 2.20 Part III).
    pub lighting: [Lighting; GROUPS],
    /// The floor area, m², of the dwelling general lighting in it (`dwelling_area`), which
    /// 2.20.3.23 reads on a dwelling unit spread over a panel and its sub-panels.
    pub dwelling_area: f64,
    /// Whether it holds a fire pump, whose locked-rotor current the overcurrent devices
    /// ahead of it carry (6.95.1.4(B)(2)(a)(1)), which heda cannot size.
    pub fire_pump: bool,
}

/// The demand groups of a feeder share: the general lighting of each Table 2.20.3.3
/// occupancy (`tables::LIGHTING_DEMAND_FACTORS`, by index), then household clothes dryers
/// (Table 2.20.3.15), household cooking appliances (Table 2.20.3.16), fastened-in-place
/// dwelling appliances (2.20.3.14) and non-dwelling receptacles (Table 2.20.3.5).
const DRYERS: usize = tables::LIGHTING_DEMAND_FACTORS.len();
const COOKING: usize = DRYERS + 1;
const FIXED: usize = DRYERS + 2;
const RECEPTACLES: usize = DRYERS + 3;
const GROUPS: usize = DRYERS + 4;

/// The loads of one demand group in a feeder share: its `connected` VA, which the demand
/// factors read, how many appliances it holds (`units`; for cooking appliances the
/// `cooking` tally too), and the share it adds (`va`, `current` and a three-phase
/// panel's split, as in `FeederShare`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lighting {
    pub connected: f64,
    pub units: f64,
    pub cooking: tables::CookingTally,
    pub va: f64,
    pub current: f64,
    pub phase_va: Option<PhaseVa>,
    pub pair_va: Option<PairVa>,
}

impl FeederShare {
    /// The share as the panel's supply sees it: a single-phase panel puts its motors on
    /// its own phase there; a three-phase one keeps theirs, its phases being the supply's.
    fn on(self, phase: &'static str) -> Self {
        if phase == phases::ALL_PHASES {
            return self;
        }
        let on =
            |motors: [Option<Motor>; 3]| motors.map(|motor| motor.map(|m| Motor { phase, ..m }));
        FeederShare {
            largest_motor: on(self.largest_motor),
            largest_breaker: on(self.largest_breaker),
            ..self
        }
    }

    /// Whether any motor stands in the share, on any line.
    pub fn has_motor(&self) -> bool {
        self.largest_motor.iter().any(Option::is_some)
    }
}

/// A motor circuit as a feeder sees it: VA, full-load current, branch breaker, and the
/// phase it loads on the panel counting it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motor {
    pub va: f64,
    pub current: f64,
    pub at: f64,
    pub phase: &'static str,
}

/// Fields every circuit shares: single-phase circuits run at 230 V (line to neutral
/// on 400Y/230 V, line to line on delta), three-phase ones at the supply's
/// line-to-line voltage (PEC 2017 2.20.1.5(A); App. D Ex. D6, D14).
fn voltage_and_phase(node: &Node, supply: Supply) -> (f64, String) {
    let voltage = if phases::is_three_phase_circuit(node) {
        supply.line_voltage()
    } else {
        230.0
    };
    (voltage, phases::circuit_phase(node, supply).to_owned())
}

/// VA and current of a node's own load (0 for a panel or the root).
fn own_load(node: &Node, supply: Supply) -> (f64, f64) {
    let load_data = node.load_data.as_ref();
    let varies = synchronous_flc(node, supply)
        .flatten()
        .or_else(|| num::stored(load_data.and_then(|d| d.varies.as_ref())))
        .unwrap_or(0.0);
    // 2.20.3.15: a household dryer is 5000 VA or its nameplate rating, whichever is larger.
    let dryer = load_data.and_then(|d| d.appliance.as_deref()) == Some(appliances::DRYER)
        && !sizing::is_motor(node.load_type());
    let va = sizing::volt_ampere(
        node.load_type(),
        load_data.and_then(|d| d.quantity).unwrap_or(0.0),
        if dryer { varies.max(DRYER_VA) } else { varies },
        supply.line_voltage(),
    );
    let va = num::finite_or_zero(va);
    let current = if phases::is_three_phase_circuit(node) {
        phases::three_phase_current_at(va, supply.line_voltage())
    } else {
        va / 230.0
    };
    (va, current)
}

/// The full-load current of a low-speed synchronous motor picked by horsepower, from
/// Table 4.30.14.4's synchronous-type column at its power factor (footnote 1;
/// 4.30.1.6(A)(1)): `None` for any other load,
/// `Some(None)` where the table has no value (400 V, under 25 or over 200 HP), the
/// picker's induction current then standing. Older files kept only that induction current,
/// which maps back to its horsepower through the 230 V column.
pub(crate) fn synchronous_flc(node: &Node, supply: Supply) -> Option<Option<f64>> {
    let data = node.load_data.as_ref()?;
    if node.load_type() != Some(THREE_P_MOTOR_HORSE_POWER)
        || data.motor_type.as_deref() != Some(motor_types::LOW_SPEED_SYNCHRONOUS)
    {
        return None;
    }
    let varies = num::stored(data.varies.as_ref());
    let horsepower = data.horsepower.as_deref().or_else(|| {
        tables::THREE_PHASE_MOTOR_FLC_230V
            .iter()
            .find(|(_, amps)| Some(*amps) == varies)
            .map(|(hp, _)| *hp)
    });
    Some(
        horsepower
            .filter(|_| supply == Supply::Delta)
            .and_then(|hp| tables::synchronous_flc_230(hp, data.synchronous_power_factor)),
    )
}

/// PEC 2017 6.95.1.4(B)(2)(a)(1) (PDF p. 716, printed 692), a fire pump's breaker.
const FIRE_PUMP_BREAKER: &str = "heda cannot size a fire pump breaker: it carries indefinitely the locked-rotor current of the largest fire pump motor and the pressure maintenance pump motors plus the full-load current of the other pump loads, the next standard size up (PEC 2017 6.95.1.4(B)(2)(a)(1)), or is a listed assembly ((a)(2)); enter its rating";
/// The same once a rating is entered: the prompt clears, the caveat stands.
const FIRE_PUMP_ENTERED: &str = "The entered fire pump breaker stands: heda cannot check it against the locked-rotor current it carries indefinitely (PEC 2017 6.95.1.4(B)(2)(a)(1)), or a listed assembly ((a)(2))";
/// The same, on every main ahead of a fire pump.
const FIRE_PUMP_MAIN: &str = "This main feeds a fire pump: an overcurrent device in the fire pump circuit carries its locked-rotor current indefinitely (PEC 2017 6.95.1.4(B)(2)(a)(1)), unless it is a feeder device under 6.95.1.3(C); heda sized it as a motor feeder";
/// PEC 2017 6.60.1.6 (PDF p. 662, printed 638), an X-ray unit's branch circuit.
const XRAY_BREAKER: &str = "heda cannot size an X-ray circuit: its conductors and breaker are at least 50 % of the momentary rating or 100 % of the long-time rating, whichever is greater (PEC 2017 6.60.1.6(A); feeders 6.60.1.6(B)); enter its breaker and conductor";
/// The same once a rating is entered: the prompt clears, the caveat stands.
const XRAY_ENTERED: &str = "The entered X-ray breaker and conductors stand: heda cannot check them against 50 % of the momentary rating or 100 % of the long-time rating, whichever is greater (PEC 2017 6.60.1.6(A); feeders 6.60.1.6(B))";

/// Several findings on one breaker or conductor, joined as one text: every rule that
/// applies says its piece, none hiding the others.
fn joined(parts: Vec<String>) -> Option<String> {
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// PEC 2017 2.40.7.8 (PDF p. 116, printed 93): a breaker's highest continuous trip
/// setting of 1200 A or more takes arc-energy reduction. `setting` is the larger of
/// the trip rating and the frame, the settings the breaker can make.
fn arc_energy_note(at: f64, ampere_frames: f64) -> Option<String> {
    let setting = at.max(ampere_frames);
    (setting >= 1200.0).then(|| {
        format!(
            "PEC 2017 2.40.7.8: this breaker's highest continuous current trip setting is {} A (1200 A or more), so arc-energy reduction applies: documentation available to those authorized to design, install, operate or inspect the installation (A), and a clearing-time reduction method — zone-selective interlocking, differential relaying, energy-reducing maintenance switching with local status indicator, or an energy-reducing active arc-flash mitigation system (B)",
            num::round(setting, 2)
        )
    })
}

/// PEC 2017 4.60.1.8(A) (PDF p. 416): a capacitor's conductors, times its rated current.
const CAPACITOR_CONDUCTOR: f64 = 1.35;

/// PEC 2017 6.20.2.3(A) (PDF p. 623) and Table 4.30.2.2(E) (PDF p. 372), intermittent duty
/// elevators, continuous rated motor: an elevator motor's conductors, times its nameplate
/// current. The largest of the row's 85/85/90/140 %, as heda does not know the rating.
const ELEVATOR_CONDUCTOR: f64 = 1.4;

/// PEC 2017 2.20.3.15: the least load of a household clothes dryer, VA.
const DRYER_VA: f64 = 5000.0;

/// `conductor_sets` / `conductor_qty` read `as number`: absent is NaN in the arithmetic.
fn count(value: Option<f64>) -> f64 {
    value.unwrap_or(f64::NAN)
}

/// The circuit's conduit: its conductors and its EGC (one for all sets), at the EGC's own
/// size and insulation (Ch. 10 Table 10.1.1.1 Note 3).
fn conduit(node: &Node, conductor_size: f64, egc: Egc) -> Conduit {
    let egc = match egc {
        Egc::Size(size) if size > 0.0 => size,
        // No EGC size: it counts as one more phase conductor.
        _ => conductor_size,
    };
    match sizing::overridden(node.overrided_conduit_size) {
        Some(size) => Conduit::Size(size),
        // No conductor fits, so neither does a conduit: -1, "none in the table".
        None if conductor_size == -1.0 => Conduit::Size(-1.0),
        None => sizing::conduit_size(
            conductor_size,
            count(node.conductor_sets) * count(node.conductor_qty),
            Rating::of(node.conductor_insulation.as_deref()),
            Some((egc, Rating::of(node.egc_insulation.as_deref()))),
        ),
    }
}

/// Why the circuit's conductor breaks a PEC rule, else `None`: `size` on sets in parallel under 50 mm²
/// (3.10.2.1(H)(1)), or a breaker of `at` that does not protect it (2.40.1.4; `next_up`
/// where (B) allows the next rating up). A motor circuit's breaker may exceed its
/// conductor's ampacity (Table 2.40.1.4(G), Article 4.30).
fn conductor_warning(
    size: f64,
    at: f64,
    ampacity: Option<f64>,
    input: ConductorInput,
    no_next_up: Option<&str>,
) -> Option<String> {
    if size < 0.0 {
        return sizing::conductor_refusal(input);
    }
    sizing::parallel_error(input.sets, size).or_else(|| {
        input
            .sizing
            .sizes_on_trip()
            .then(|| sizing::protection_error(at, size, ampacity, no_next_up))
            .flatten()
    })
}

/// The engineer's EGC, else Table 2.50.6.13's for `at`, grown by 2.50.6.13(B) when the
/// conductors are upsized from `minimum` (what carries the load) to `conductor_size`.
fn egc(node: &Node, at: f64, conductor_size: f64, minimum: f64) -> Egc {
    if let Some(size) = sizing::overridden(node.overrided_egc_size) {
        return Egc::Size(size);
    }
    match sizing::egc_size(at) {
        Egc::Size(table) => Egc::Size(sizing::egc_increased(table, conductor_size, minimum)),
        other => other,
    }
}

/// Cached load rows plus the derived graph facts a schedule pass shares. Rows are kept
/// across edits; derived facts depend only on the graph and are cleared when it changes.
/// Dwelling-unit subtree areas are the exception: they persist across edits (a
/// recompute would re-walk the whole unit subtree) until the session invalidates the
/// roots an edit touched.
#[derive(Debug, Default, Clone)]
pub struct LoadMemo {
    rows: HashMap<String, LoadRow>,
    dwelling_areas: HashMap<String, f64>,
    derived: Derived,
}

impl LoadMemo {
    pub fn remove(&mut self, id: &str) {
        self.rows.remove(id);
    }

    /// Drops graph-derived facts after an edit; cached rows stay until recomputed.
    pub fn clear_derived(&mut self) {
        self.derived = Derived::default();
    }

    /// Drops the cached dwelling-unit area of each `root` (the unit roots an edit
    /// touched), leaving every other unit's area intact.
    pub fn invalidate_dwelling_areas(&mut self, roots: &[String]) {
        for root in roots {
            self.dwelling_areas.remove(root);
        }
    }
}

#[derive(Debug, Default, Clone)]
struct Derived {
    small_dwelling: Option<bool>,
    parents: HashMap<String, ParentSummary>,
    panel_decisions: HashMap<String, Option<bool>>,
    unit_panels: HashMap<String, bool>,
    top_dwelling_root: HashMap<String, Option<String>>,
    service_ratings: HashMap<String, Option<f64>>,
    first_panels: HashMap<String, Option<String>>,
}

/// Per-parent facts the schedule helpers read repeatedly: the children of one panel are
/// scanned once per graph state instead of once per row.
#[derive(Debug, Default, Clone, Copy)]
struct ParentSummary {
    marked: bool,
    dwelling_or_hotel_lighting: bool,
    any_lighting: bool,
    all_lighting_dwelling_or_hotel: bool,
    dwelling_lighting: bool,
    other_lighting: bool,
    office_receptacles: f64,
    has_dwelling_area: bool,
}

/// `load_row` without cloning a cached row: borrowed on a hit, owned only when the
/// row had to be computed. Leaf consumers read a few fields and drop the row before
/// the next memo call, so they never hold the borrow across one.
pub fn load_row_cow<'g, 'm>(
    graph: &'g Graph,
    node: &'g Node,
    memo: &'m mut LoadMemo,
) -> Cow<'m, LoadRow> {
    if memo.rows.contains_key(&node.id) {
        Cow::Borrowed(&memo.rows[&node.id])
    } else {
        Cow::Owned(load_row(graph, node, memo))
    }
}

/// One load-schedule row, memoized per node. A panel's row totals its circuits.
pub fn load_row<'g>(graph: &'g Graph, node: &'g Node, memo: &mut LoadMemo) -> LoadRow {
    if let Some(row) = memo.rows.get(&node.id) {
        return row.clone();
    }
    let circuit = Circuit::of(graph, node);
    let supply = circuit.supply;
    let mut row = match &node.panel_data {
        Some(panel_data) => panel_row(graph, panel_data, circuit, memo),
        None => own_row(graph, circuit, memo),
    };
    row.phase_loads = phase_loads(supply, &row);
    memo.rows.insert(node.id.clone(), row.clone());
    row
}

/// What every row starts from: the node on its supply, and how its conductors are sized.
struct Circuit<'g> {
    node: &'g Node,
    supply: Supply,
    voltage: f64,
    phase: String,
    label: &'static str,
    min_poles: u8,
    /// Wound-rotor and design letters B, C, D are polyphase motor types (Table 4.30.4.2 "AC
    /// polyphase motors other than wound-rotor"; Table 4.30.14.5(B)).
    motor_type: Option<&'g str>,
    /// Fed straight from a premises transformer (a supply that is not the service but has
    /// a transformer): its conductors are transformer secondary conductors, which PEC 2017
    /// 2.40.2.1(C) denies 2.40.1.4(B)'s next rating up.
    transformer_secondary: bool,
}

/// Why a circuit's conductors may not take 2.40.1.4(B)'s next rating up.
const SECONDARY: &str = "2.40.2.1(C), transformer secondary conductors";
const COOKING_CIRCUIT: &str = "2.10.2.2(A)(3), a household cooking appliance";
const RECEPTACLE_CIRCUIT: &str = "2.40.1.4(B)(1), a circuit of several receptacles";

impl<'g> Circuit<'g> {
    fn of(graph: &'g Graph, node: &'g Node) -> Self {
        let parent = node.parent_id.as_deref().and_then(|id| graph.get(id));
        let supply = phases::supply_of(parent);
        let transformer_secondary = parent
            .filter(|p| p.node_type == "root")
            .and_then(|p| p.highest_unit_form.as_ref())
            .is_some_and(|form| {
                form.is_service == Some(false) && num::positive(form.transformer_kva).is_some()
            });
        let (voltage, phase) = voltage_and_phase(node, supply);
        let load_type = node.load_type();
        Circuit {
            node,
            supply,
            voltage,
            label: phases::label(&phase),
            phase,
            min_poles: phases::min_poles(node, phases::supply_phase_of(graph.root())),
            motor_type: node
                .load_data
                .as_ref()
                .and_then(|d| d.motor_type.as_deref())
                .filter(|_| {
                    sizing::is_motor(load_type)
                        && load_type.is_some_and(|t| sizing::THREE_PHASE_LOAD_TYPES.contains(&t))
                }),
            transformer_secondary,
        }
    }

    fn input(
        &self,
        current: f64,
        at: f64,
        sizing: Sizing<'g>,
        ambient_temp: f64,
        next_up: bool,
    ) -> ConductorInput<'g> {
        ConductorInput {
            sets: count(self.node.conductor_sets),
            qty: count(self.node.conductor_qty),
            ambient_temp,
            sizing,
            at,
            current,
            rating: Rating::of(self.node.conductor_insulation.as_deref()),
            design_letter: sizing::has_design_letter(self.motor_type),
            next_up: next_up && !self.transformer_secondary,
            nonlinear_neutral: self
                .node
                .panel_data
                .as_ref()
                .and_then(|p| p.nonlinear_loads)
                .unwrap_or(false),
        }
    }
}

/// A panel's row: its circuits' totals, and its main and feeder sized on its feeder load.
fn panel_row<'g>(
    graph: &'g Graph,
    panel_data: &'g PanelData,
    circuit: Circuit<'g>,
    memo: &mut LoadMemo,
) -> LoadRow {
    let node = circuit.node;
    let panel_supply = Supply::of(node.panel_phase());
    let children: Vec<&Node> = graph.children(&node.id).collect();
    // Populate every child's row first (each computes and caches its subtree), then
    // borrow them: cloning each owned row here would copy every circuit's strings
    // for every ancestor panel recomputed.
    for child in &children {
        drop(load_row_cow(graph, child, memo));
    }
    let unit_over_150 = dwelling_unit_over_150(graph, node, memo);
    let (totals, feeder) = {
        let circuits: Vec<(&Node, &LoadRow)> = children
            .iter()
            .map(|child| (*child, &memo.rows[&child.id]))
            .collect();
        let totals = phases::panel_totals(
            node,
            &circuits
                .iter()
                .map(|(_, row)| CircuitTotal {
                    va: row.va,
                    current: row.current_exact,
                    phase: &row.phase,
                    split: split(panel_supply, row.phase_va, row.pair_va),
                })
                .collect::<Vec<_>>(),
        );
        let feeder = feeder_load(node, &circuits, unit_over_150);
        (totals, feeder)
    };
    let motors = feeder.share.has_motor();
    let motor_only = motors && !feeder.share.others;
    let trip = sizing::feeder_trip(feeder.load, feeder.ceiling, motor_only);
    let service_minimum = service_minimum(graph, node, memo);
    let service_at = trip.max(service_minimum);
    let overridden_at = num::positive(node.overrided_at);
    let main_at = overridden_at.unwrap_or(service_at);
    // No standard rating between the load and the 4.30.5.2(A) ceiling (the two fall
    // between adjacent ratings): 2.15.1.3's "not less than the load" puts the computed
    // main a rating over the ceiling, which only 4.30.5.2(B) permits, on the conductors'
    // ampacity: they are sized under it as any main's are (2.40.1.4).
    let past_ceiling =
        motors && !motor_only && overridden_at.is_none() && trip > feeder.ceiling + 1e-9;
    let main_current = num::round(totals.current, 2);
    let ambient_temp = sizing::rooftop_ambient(
        num::positive(panel_data.ambient_temperature).unwrap_or(30.0),
        panel_data.near_roof,
    );
    let main_sizing = if motors && !past_ceiling {
        // The service conductors carry at least the 2.30.6.10 minimum, whatever the
        // motor breaker: PEC 2017 2.30.4.3(B) for the (A)–(D) minimums; heda holds the
        // (E) one the same way (2.30.7.1(A) Ex. No. 2 would allow the next standard
        // size up).
        circuit.input(
            feeder.load.max(service_minimum),
            main_at,
            Sizing::MotorFeeder,
            ambient_temp,
            false,
        )
    } else {
        // 2.15.1.2(A)(1): the feeder conductors carry its load, the main being the next
        // rating up where 2.40.1.4(B) allows it.
        circuit.input(
            feeder.load.max(service_minimum),
            main_at,
            Sizing::Main,
            ambient_temp,
            true,
        )
    };
    let main_minimum_size = sizing::conductor_size(main_sizing);
    // The supply rules edit already refuses (`phases::supply_error`), shown on the row
    // so a file opened with a mismatched tree (a 3P-Y panel under a delta supply, no
    // transformer modeled) says why instead of sizing silently.
    let supply_warning = {
        let parent = node.parent_id.as_deref().and_then(|id| graph.get(id));
        phases::supply_error(node, parent, &children).map(str::to_owned)
    };
    let overridden_size = sizing::overridden(node.overrided_conductor_size);
    let main_conductor_size = overridden_size.unwrap_or(main_minimum_size);
    let main_ampacity = sizing::allowable_ampacity(main_conductor_size, main_sizing);
    // Every rule that applies to the main says its piece: a fire-pump note, a ceiling
    // and the 1200 A arc-energy note do not hide one another, up the whole tree.
    let conductor_warnings = joined(
        [
            sizing::wet_location_error(node.conductor_insulation.as_deref(), panel_data.near_roof),
            conductor_warning(
                main_conductor_size,
                main_at,
                main_ampacity,
                main_sizing,
                circuit.transformer_secondary.then_some(SECONDARY),
            ),
            overridden_size.and_then(|_| {
                let ampacity = main_ampacity?;
                (ampacity < feeder.load).then(|| {
                    format!(
                        "The overridden {} mm² main conductors carry {ampacity} A, less than the feeder load, {} A (PEC 2017 2.15.1.2(A)(1), 4.30.2.4)",
                        main_conductor_size,
                        num::round(feeder.load, 2)
                    )
                })
            }),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    let mut breaker_warnings: Vec<String> = Vec::new();
    let mut breaker_notes: Vec<String> = Vec::new();
    if feeder.share.fire_pump {
        breaker_notes.push(FIRE_PUMP_MAIN.to_owned());
    }
    // Past 4.30.5.2(A)'s ceiling a motor feeder's main stands only on its conductors'
    // ampacity, (B); a service main the same, by 2.30.7.1(A) and its Ex. No. 1 and 2.
    if motors && overridden_at.is_some() && main_at > feeder.ceiling + 1e-9 {
        if let Some(why) = sizing::protection_error(
            main_at,
            main_conductor_size,
            main_ampacity,
            circuit.transformer_secondary.then_some(SECONDARY),
        ) {
            breaker_warnings.push(format!(
                "The {main_at} A main is over the {} A ceiling of PEC 2017 4.30.5.2(A) for a motor feeder (the largest branch breaker plus the other motors' full-load currents), which 4.30.5.2(B) and, for a service, 2.30.7.1(A) allow only where it protects its conductors",
                num::round(feeder.ceiling, 2)
            ));
            breaker_warnings.push(why);
        }
    }
    // A note, not a warning: heda chose this rating, no rating fits under the ceiling and
    // the conductors carry it (an overridden main over the ceiling, above, still warns).
    if past_ceiling {
        breaker_notes.push(format!(
            "The {trip} A main is the next standard rating above the {} A feeder load, past the {} A ceiling of PEC 2017 4.30.5.2(A) (the largest branch breaker plus the other loads): no standard rating sits between load and ceiling, and 2.15.1.3 requires not less than the load, so the conductors are sized for it as 4.30.5.2(B) permits (2.40.1.4)",
            num::round(feeder.load, 2),
            num::round(feeder.ceiling, 2)
        ));
    }
    if let Some(note) = arc_energy_note(
        main_at,
        num::positive(node.overrided_ampere_frames).unwrap_or(main_at),
    ) {
        breaker_notes.push(note);
    }
    if let Some(refusal) = sizing::breaker_refusal(main_at) {
        breaker_warnings.push(refusal);
    }
    let breaker_warning = joined(breaker_warnings);
    let breaker_note = joined(breaker_notes);
    LoadRow {
        load_description: num::text(panel_data.name.as_deref())
            .unwrap_or("")
            .to_owned(),
        voltage: circuit.voltage,
        phase: circuit.phase,
        va: totals.va,
        at: main_at,
        current: main_current,
        current_exact: totals.current,
        conductor_size: main_conductor_size,
        // PEC 2017 Table 2.50.6.13 sizes the EGC on the overcurrent device ahead of it: the main.
        egc_size: egc(node, main_at, main_conductor_size, main_minimum_size),
        conduit_size: conduit(
            node,
            main_conductor_size,
            egc(node, main_at, main_conductor_size, main_minimum_size),
        ),
        ampere_frames: num::positive(node.overrided_ampere_frames).unwrap_or(main_at),
        phase_va: totals.phase_va,
        pair_va: totals.pair_va,
        line_current: totals.line_current,
        balanced_current: totals.balanced_current,
        unbalance: totals.unbalance,
        ampacity: main_ampacity,
        phase_loads: None,
        overload: None,
        conductor_warning: conductor_warnings,
        conductor_note: None,
        breaker_warning,
        breaker_note,
        load_warning: supply_warning,
        min_poles: circuit.min_poles,
        feeder: feeder.share.on(circuit.label),
        feeder_load: Some(feeder.load),
    }
}

/// A load's row: its own VA and current, and its branch breaker and conductors.
fn own_row<'g>(graph: &'g Graph, circuit: Circuit<'g>, memo: &mut LoadMemo) -> LoadRow {
    let node = circuit.node;
    let load_type = node.load_type();
    let load_data = node.load_data.as_ref();
    let ambient_temp = sizing::rooftop_ambient(
        num::positive(load_data.and_then(|d| d.ambient_temperature)).unwrap_or(30.0),
        load_data.and_then(|d| d.near_roof),
    );
    let (va, current) = own_load(node, circuit.supply);
    let continuous = load_data.and_then(|d| d.continuous).unwrap_or(true);
    let dwelling_circuit = load_data
        .and_then(|d| d.dwelling_circuit.as_deref())
        .is_some_and(|c| sizing::DWELLING_CIRCUITS.contains(&c))
        || single_dwelling_circuit(graph).is_some_and(|only| only.id == node.id);
    let outlets = load_data.and_then(|d| d.quantity).unwrap_or(0.0);
    let motor = sizing::is_motor(load_type);
    // A motor row is that many motors on one branch circuit (4.30.4.3); a quantity that is
    // no whole count (refused on edit, possible in older files) stays one motor of its current.
    let motors = if outlets >= 1.0 && outlets.fract() == 0.0 {
        outlets
    } else {
        1.0
    };
    let flc = current / motors;
    let kind = equipment_of(load_data, load_type, motor);
    let at = num::positive(node.overrided_at).unwrap_or_else(|| {
        if kind == Some(equipment::HERMETIC_COMPRESSOR) {
            sizing::compressor_trip(flc, motors)
        } else if kind == Some(equipment::WELDER) {
            sizing::welder_trip(current)
        } else if matches!(kind, Some(equipment::FIRE_PUMP | equipment::XRAY)) {
            // 6.95.1.4(B)(2)(a)(1) and 6.60.1.6(A) size it on values heda has no input for.
            0.0
        } else if motor {
            sizing::motor_trip(flc, motors, circuit.motor_type)
        } else {
            sizing::ampere_trip(current, load_type, continuous, dwelling_circuit, outlets)
        }
    });
    // 2.10.2.2(A)(3): a household cooking appliance's conductors carry the circuit rating.
    let cooking = load_data.and_then(|d| d.appliance.as_deref()) == Some(appliances::COOKING);
    let own_sizing = if kind == Some(equipment::WELDER) {
        // 6.30.2.1(A): the conductors carry I1max (a 100 % duty cycle); 6.30.2.2(B): the
        // breaker is at most 200 % of their ampacity, in place of 2.40.1.4 (Table 2.40.1.4(G)).
        // heda sizes at 200 % itself; the next rating up that 6.30.2.2 permits is the check's.
        circuit.input(
            current.max(at / 2.0),
            at,
            Sizing::MotorFeeder,
            ambient_temp,
            false,
        )
    } else if motor {
        let load = if kind == Some(equipment::ELEVATOR) {
            // 6.20.2.3(A): 140 % of each motor's nameplate current (Table 4.30.2.2(E)).
            flc * motors * ELEVATOR_CONDUCTOR
        } else {
            sizing::motor_group_load(flc, motors)
        };
        circuit.input(load, at, Sizing::MotorFeeder, ambient_temp, false)
    } else {
        // 2.40.1.4(B): an individual branch circuit's conductor carries its load (125 % of a
        // continuous one, 2.10.2.2(A)(1)), the breaker being the next rating up; multioutlet
        // and 2.10.1.11(C) dwelling circuits carry their rating (Table 2.10.2.7), as do a
        // household cooking appliance's.
        let factor = sizing::load_factor(load_type, continuous).unwrap_or(f64::NAN);
        // 4.60.1.8(A): a capacitor's conductors carry 135 % of its rated current at least.
        let factor = if kind == Some(equipment::CAPACITOR) {
            factor.max(CAPACITOR_CONDUCTOR)
        } else {
            factor
        };
        let next_up = !dwelling_circuit && !cooking && !sizing::is_multioutlet(load_type, outlets);
        circuit.input(
            current * factor,
            at,
            Sizing::of(load_type),
            ambient_temp,
            next_up,
        )
    };
    let minimum_size = sizing::conductor_size(own_sizing);
    let conductor_size = sizing::overridden(node.overrided_conductor_size).unwrap_or(minimum_size);
    let ampacity = sizing::allowable_ampacity(conductor_size, own_sizing);
    // Every finding on the row, none hiding another: errors in the warnings, what a
    // rule asks of a compliant breaker or conductor in the notes.
    let mut conductor_warnings: Vec<String> = Vec::new();
    conductor_warnings.extend(sizing::wet_location_error(
        node.conductor_insulation.as_deref(),
        load_data.and_then(|d| d.near_roof),
    ));
    // No next size up on a circuit of several receptacles (2.40.1.4(B)(1)) or of a
    // household cooking appliance (2.10.2.2(A)(3)).
    conductor_warnings.extend(conductor_warning(
        conductor_size,
        at,
        ampacity,
        own_sizing,
        if circuit.transformer_secondary {
            Some(SECONDARY)
        } else if cooking {
            Some(COOKING_CIRCUIT)
        } else {
            (load_type == Some(CONVENIENCE_OUTLET) && outlets >= 2.0).then_some(RECEPTACLE_CIRCUIT)
        },
    ));
    // 6.30.2.1(A): a welder's conductors carry I1max (heda's 100 % duty cycle), less only on
    // I1eff or the Table 6.30.2.1(A) duty-cycle factor; 6.30.2.2(B): its breaker is at most
    // 200 % of their ampacity, or the next higher standard rating.
    if kind == Some(equipment::WELDER) {
        if let Some(ampacity) = ampacity {
            if ampacity < current - 1e-9 {
                conductor_warnings.push(format!(
                    "The {} mm² welder conductors carry {ampacity} A, less than I1max, {} A (PEC 2017 6.30.2.1(A), taken at a 100 % duty cycle); a lower conductor stands only on I1eff or the Table 6.30.2.1(A) duty-cycle factor",
                    num::display(conductor_size),
                    num::round(current, 2)
                ));
            }
            let limit = sizing::welder_limit(ampacity);
            if at > limit + 1e-9 {
                conductor_warnings.push(format!(
                    "The {at} A breaker is over 200 % of the {ampacity} A the {} mm² welder conductors carry, or the next higher standard rating: {} A at most (PEC 2017 6.30.2.2(B))",
                    num::display(conductor_size),
                    num::display(limit)
                ));
            }
        }
    }
    let conductor_note = (kind == Some(equipment::ELEVATOR)).then(|| {
        format!(
            "The conductors carry {} A, 140 % of the nameplate current of a continuous rated elevator motor (PEC 2017 6.20.2.3(A), Table 4.30.2.2(E)); a short-time rated motor may take its own column",
            num::round(flc * motors * ELEVATOR_CONDUCTOR, 2)
        )
    });
    let mut breaker_warnings: Vec<String> = Vec::new();
    let mut breaker_notes: Vec<String> = Vec::new();
    // A 2.10.1.11(C) dwelling circuit is 20 A, which already says what it may supply;
    // past it the load must be split.
    let branch_warning = if dwelling_circuit {
        (at <= 0.0).then(|| "PEC 2017 2.10.1.11(C) circuits are 20 A: split this load".to_owned())
    } else {
        sizing::multioutlet_warning(load_type, outlets, current, continuous, at)
    };
    breaker_warnings.extend(branch_warning);
    match kind {
        Some(equipment::FIRE_PUMP) => {
            if at > 0.0 {
                breaker_notes.push(FIRE_PUMP_ENTERED.to_owned());
            } else {
                breaker_warnings.push(FIRE_PUMP_BREAKER.to_owned());
            }
        }
        Some(equipment::XRAY) => {
            if at > 0.0 {
                breaker_notes.push(XRAY_ENTERED.to_owned());
            } else {
                breaker_warnings.push(XRAY_BREAKER.to_owned());
            }
        }
        Some(equipment::HERMETIC_COMPRESSOR) => {
            let note = sizing::compressor_breaker_note(at, flc, motors);
            if at > sizing::compressor_limit(flc, motors) + 1e-9 {
                breaker_warnings.push(note);
            } else {
                breaker_notes.push(note);
            }
        }
        Some(equipment::WELDER) => {
            let limit = sizing::welder_limit(current);
            if at > limit + 1e-9 {
                breaker_warnings.push(format!(
                    "An arc welder's breaker may not exceed 200 % of I1max, {} A (PEC 2017 6.30.2.2(A)), or the next higher standard rating where that is not one (6.30.2.2): {} A at most; the conductors carry I1max, a 100 % duty cycle: I1eff or the Table 6.30.2.1(A) factor may lower them (6.30.2.1(A))",
                    num::round(current * 2.0, 2),
                    num::display(limit)
                ));
            } else {
                breaker_notes.push(format!(
                    "An arc welder's breaker is at most 200 % of I1max, {} A (PEC 2017 6.30.2.2(A)), or the next higher standard rating where that is not one (6.30.2.2); the conductors carry I1max, a 100 % duty cycle: I1eff or the Table 6.30.2.1(A) factor may lower them (6.30.2.1(A))",
                    num::round(current * 2.0, 2)
                ));
            }
        }
        Some(equipment::CAPACITOR) => breaker_notes.push(format!(
            "The conductors carry {} A, 135 % of the capacitor's rated current (PEC 2017 4.60.1.8(A)); its breaker is as low as practicable (4.60.1.8(B))",
            num::round(current * CAPACITOR_CONDUCTOR, 2)
        )),
        _ => {
            if motor {
                breaker_warnings.extend(
                    sizing::motor_breaker_error(at, flc, motors, circuit.motor_type),
                );
            }
        }
    }
    if synchronous_flc(node, circuit.supply) == Some(None) {
        breaker_warnings.push(
            "PEC 2017 Table 4.30.14.4 has synchronous full-load currents only at 230 V, 25-200 hp: heda used the induction value; enter this motor's full-load current as a rated-current motor".to_owned(),
        );
    }
    if let Some(note) = arc_energy_note(
        at,
        num::positive(node.overrided_ampere_frames).unwrap_or(at),
    ) {
        breaker_notes.push(note);
    }
    breaker_warnings.extend(sizing::breaker_refusal(at));
    let conductor_warning = joined(conductor_warnings);
    let breaker_warning = joined(breaker_warnings);
    let breaker_note = joined(breaker_notes);

    LoadRow {
        load_description: num::text(load_data.and_then(|d| d.load_description.as_deref()))
            .unwrap_or("")
            .to_owned(),
        voltage: circuit.voltage,
        phase: circuit.phase,
        va,
        at,
        current: num::round(current, 2),
        current_exact: current,
        conductor_size,
        egc_size: egc(node, at, conductor_size, minimum_size),
        conduit_size: conduit(
            node,
            conductor_size,
            egc(node, at, conductor_size, minimum_size),
        ),
        ampere_frames: num::positive(node.overrided_ampere_frames).unwrap_or(at),
        phase_va: None,
        pair_va: None,
        line_current: None,
        balanced_current: None,
        unbalance: None,
        ampacity,
        phase_loads: None,
        overload: overload(load_data, load_type),
        conductor_warning,
        conductor_note,
        breaker_warning,
        breaker_note,
        load_warning: phases::supply_error(
            node,
            node.parent_id.as_deref().and_then(|id| graph.get(id)),
            &[],
        )
        .map(str::to_owned)
        .or_else(|| load_warning(graph, node, va, at, memo)),
        min_poles: circuit.min_poles,
        feeder_load: None,
        feeder: if motor {
            // A fire pump has no breaker heda sizes: its feeders see it as any motor's.
            let share_at = if at > 0.0 {
                at
            } else {
                sizing::motor_trip(flc, motors, circuit.motor_type)
            };
            FeederShare {
                fire_pump: kind == Some(equipment::FIRE_PUMP),
                ..motor_share(va, current, motors, share_at, circuit.label)
            }
        } else {
            load_share(graph, node, va, current, continuous, memo)
        },
    }
}

/// The equipment a load is (`model::equipment`), where it is of the load's kind: a motor
/// kind on a motor load, another on any other load but general lighting, whose form
/// offers no equipment at all (a welder's or capacitor's sizing on a lighting row would
/// size it wrong, and a stale value switched over from another type stays hidden there).
fn equipment_of<'a>(
    load_data: Option<&'a LoadData>,
    load_type: Option<&str>,
    motor: bool,
) -> Option<&'a str> {
    (load_type != Some(GENERAL_LIGHTING))
        .then_some(())
        .and_then(|_| load_data.and_then(|d| d.equipment.as_deref()))
        .filter(|kind| equipment::MOTORS.contains(kind) == motor)
}

/// A motor's largest overload relay rating, when its nameplate current is given.
fn overload(load_data: Option<&LoadData>, load_type: Option<&str>) -> Option<f64> {
    load_data
        .filter(|_| sizing::is_motor(load_type))
        .and_then(|d| {
            Some((
                d.nameplate_current.filter(|&c| c > 0.0)?,
                d.nameplate_marked,
            ))
        })
        .map(|(current, marked)| sizing::overload_rating(current, marked.unwrap_or(false)))
}

/// A motor row's feeder share: one of its motors is the largest for 4.30.2.4's 25 %; its
/// branch device stands in for all of their full-load currents in the 4.30.5.2(A) ceiling.
/// A motor of no full-load current (0 A, only from an opened file or a field patch)
/// stands in neither: its breaker-over-current factor would be at/0, and 0 × ∞ NaN
/// would silently drop its line from the ceiling above.
fn motor_share(va: f64, current: f64, motors: f64, at: f64, label: &'static str) -> FeederShare {
    let motor = (current > 0.0).then_some(Motor {
        va: va / motors,
        current: current / motors,
        at,
        phase: label,
    });
    let breaker = (current > 0.0).then_some(Motor {
        va,
        current,
        at,
        phase: label,
    });
    FeederShare {
        va,
        current,
        largest_motor: [motor, None, None],
        largest_breaker: [breaker, None, None],
        others: false,
        phase_va: None,
        pair_va: None,
        lighting: Default::default(),
        dwelling_area: 0.0,
        fire_pump: false,
    }
}

/// Any other load's feeder share, its demand group's VA kept apart.
fn load_share(
    graph: &Graph,
    node: &Node,
    va: f64,
    current: f64,
    continuous: bool,
    memo: &mut LoadMemo,
) -> FeederShare {
    let load_data = node.load_data.as_ref();
    // An unknown load type has no factor; it adds its VA as it is.
    let factor = sizing::load_factor(node.load_type(), continuous).unwrap_or(1.0);
    let mut lighting: [Lighting; GROUPS] = Default::default();
    if let Some(class) = demand_group(graph, node, memo) {
        let units = load_data.and_then(|d| d.quantity).unwrap_or(0.0);
        lighting[class] = Lighting {
            connected: va,
            units,
            cooking: if class == COOKING {
                tables::CookingTally::of(units, va / units)
            } else {
                Default::default()
            },
            va: va * factor,
            current: current * factor,
            phase_va: None,
            pair_va: None,
        };
    }
    FeederShare {
        va: va * factor,
        current: current * factor,
        largest_motor: [None; 3],
        largest_breaker: [None; 3],
        others: va > 0.0,
        phase_va: None,
        pair_va: None,
        lighting,
        dwelling_area: dwelling_area(node).unwrap_or(0.0),
        fire_pump: false,
    }
}

/// Where a load is below what PEC 2017 Article 2.20 Part II calculates it at: a general
/// lighting load under its occupancy's Table 2.20.2.3 unit load, "the minimum lighting
/// load" (2.20.2.3); a receptacle outlet under 180 VA outside a dwelling unit (2.20.2.5(I),
/// which (J) leaves out for dwellings); and a dwelling's general-use receptacle of 20 A or
/// less given a load next to the general lighting load that already holds it
/// (2.20.2.5(J)(1)), which only adds to the feeder.
fn load_warning(
    graph: &Graph,
    node: &Node,
    va: f64,
    at: f64,
    memo: &mut LoadMemo,
) -> Option<String> {
    let data = node.load_data.as_ref()?;
    let varies = num::stored(data.varies.as_ref()).unwrap_or(0.0);
    match node.load_type()? {
        GENERAL_LIGHTING => {
            let (_, label, unit_load) = tables::GENERAL_LIGHTING_UNIT_LOADS
                .iter()
                .find(|(occupancy, _, _)| data.occupancy.as_deref() == Some(*occupancy))?;
            if varies < *unit_load {
                return Some(format!("PEC 2017 Table 2.20.2.3 sets at least {unit_load} VA/m² for {label} (2.20.2.3): this load is {} VA/m²", num::display(varies)));
            }
            office_receptacle_warning(graph, node, memo)
        }
        CONVENIENCE_OUTLET => {
            // (J)(1) counts dwelling receptacles in the dwelling lighting load; on a
            // mixed panel (a shop-house's store beside its dwelling) the store's
            // receptacles are their own required load, so warn only when every
            // lighting row on the panel is a dwelling's or a hotel's.
            let lighting = all_lighting_dwelling_or_hotel(graph, node, memo);
            // Small-appliance and laundry circuits are added at 1500 VA (2.20.3.13).
            let general_use = !matches!(
                data.dwelling_circuit.as_deref(),
                Some("small_appliance" | "laundry")
            );
            if lighting && general_use && va > 0.0 && at <= 20.0 {
                return Some("PEC 2017 2.20.2.5(J)(1) puts a dwelling's general-use receptacles of 20 A or less in its general lighting load, with no additional load: this load counts them again".into());
            }
            let dwelling = in_dwelling(graph, node, memo);
            (!dwelling && varies < RECEPTACLE_VA).then(|| {
                format!("PEC 2017 2.20.2.5(I) calculates a receptacle outlet at no less than {RECEPTACLE_VA} VA for each single or multiple receptacle on one yoke (90 VA a receptacle for four or more): this load is {} VA an outlet", num::display(varies))
            })
        }
        _ => None,
    }
}

/// PEC 2017 2.20.2.5(K): the receptacle load of a bank or office is the larger of
/// 2.20.2.5(I)'s and 11 VA/m² of its floor area, the quantity of its general lighting load.
// shortcut: counts the receptacle outlets on the lighting load's own panel only.
fn office_receptacle_warning(graph: &Graph, node: &Node, memo: &mut LoadMemo) -> Option<String> {
    let data = node.load_data.as_ref()?;
    let bank_or_office = matches!(
        data.occupancy.as_deref(),
        Some(occupancies::BANKS | occupancies::OFFICES)
    );
    let area = data.quantity.filter(|_| bank_or_office)?;
    let least = OFFICE_RECEPTACLE_VA_PER_M2 * area;
    let receptacles = parent_summary(graph, node.parent_id.as_deref()?, memo).office_receptacles;
    (receptacles < least).then(|| {
        format!("PEC 2017 2.20.2.5(K) calculates the receptacle load of a bank or office at the larger of 180 VA an outlet and {OFFICE_RECEPTACLE_VA_PER_M2} VA/m², {} VA for {} m²: the receptacle outlets on this panel add {} VA", num::display(least), num::display(area), num::display(receptacles))
    })
}

const OFFICE_RECEPTACLE_VA_PER_M2: f64 = 11.0;

/// PEC 2017 2.20.2.5(I): the least load of a receptacle outlet, VA a yoke.
const RECEPTACLE_VA: f64 = 180.0;

fn marked_dwelling(node: &Node) -> bool {
    node.load_data
        .as_ref()
        .is_some_and(|d| d.dwelling_circuit.is_some())
}

/// The children of `parent` summarized once per graph state: sibling scans are asked
/// for on every load row, so scanning them per row is quadratic on a wide panel.
fn parent_summary(graph: &Graph, parent: &str, memo: &mut LoadMemo) -> ParentSummary {
    if let Some(summary) = memo.derived.parents.get(parent) {
        return *summary;
    }
    let mut summary = ParentSummary {
        all_lighting_dwelling_or_hotel: true,
        ..Default::default()
    };
    for child in graph.children(parent) {
        let data = child.load_data.as_ref();
        if data.is_some_and(|d| d.dwelling_circuit.is_some()) {
            summary.marked = true;
        }
        if child.load_type() == Some(GENERAL_LIGHTING) {
            summary.any_lighting = true;
            let occupancy = data.and_then(|d| d.occupancy.as_deref());
            if matches!(occupancy, Some(occupancies::DWELLING | occupancies::HOTELS)) {
                summary.dwelling_or_hotel_lighting = true;
            } else {
                summary.all_lighting_dwelling_or_hotel = false;
            }
            if occupancy == Some(occupancies::DWELLING) {
                summary.dwelling_lighting = true;
            } else {
                summary.other_lighting = true;
            }
        }
        if child.load_type() == Some(CONVENIENCE_OUTLET) {
            if let Some(data) = data {
                summary.office_receptacles +=
                    data.quantity.unwrap_or(0.0) * num::stored(data.varies.as_ref()).unwrap_or(0.0);
            }
        }
        if dwelling_area(child).is_some() {
            summary.has_dwelling_area = true;
        }
    }
    memo.derived.parents.insert(parent.to_owned(), summary);
    summary
}

/// Whether the project is a dwelling unit of at most 50 m² (`small_dwelling`).
fn small_dwelling(graph: &Graph, memo: &mut LoadMemo) -> bool {
    if let Some(value) = memo.derived.small_dwelling {
        return value;
    }
    let value = graph
        .root()
        .and_then(|root| root.highest_unit_form.as_ref())
        .and_then(|form| form.small_dwelling)
        == Some(true);
    memo.derived.small_dwelling = Some(value);
    value
}

/// Whether a load is in a dwelling unit, as far as heda can tell: it or a load on the same
/// panel (one unit's, 2.40.2.4(B)) is a 2.10.1.11(C) dwelling circuit, its panel has a
/// dwelling's or hotel's general lighting (`has_dwelling_lighting`), or the project is a
/// small dwelling. Hotels count here: 2.20.2.5(J) puts a hotel's receptacles in its
/// lighting load. The demand factors instead read `in_dwelling_unit`.
fn in_dwelling(graph: &Graph, node: &Node, memo: &mut LoadMemo) -> bool {
    if marked_dwelling(node) || small_dwelling(graph, memo) {
        return true;
    }
    let Some(parent) = node.parent_id.as_deref() else {
        return false;
    };
    let summary = parent_summary(graph, parent, memo);
    summary.marked || summary.dwelling_or_hotel_lighting
}

/// Whether a load is in a dwelling unit for Article 2.20 Part III's dwelling-only demand
/// factors (2.20.3.14, Tables 2.20.3.15 and 2.20.3.16): a hotel is not a dwelling unit
/// (Article 1.1: a dwelling unit needs cooking facilities; Table 2.20.2.3's hotel row is
/// for premises "without provision for cooking by tenants"), so dwellings only, and the
/// whole subtree under a panel with dwelling general lighting and no other occupancy's
/// (a unit's panel with its sub-panels, 2.40.2.4(B)), plus a 2.10.1.11(C) dwelling circuit
/// on the load or any panel above it, or a small-dwelling project. The nearest panel
/// carrying general lighting decides: a shop-house panel with a dwelling row and a
/// store's range on it is mixed, not a dwelling unit, so the store's appliances keep
/// 100 % (the safe side) unless the load itself is a dwelling circuit.
fn in_dwelling_unit(graph: &Graph, node: &Node, memo: &mut LoadMemo) -> bool {
    if marked_dwelling(node) || small_dwelling(graph, memo) {
        return true;
    }
    let Some(parent) = node.parent_id.as_deref() else {
        return false;
    };
    resolved_unit_panel(graph, parent, memo)
}

/// What one panel says about `in_dwelling_unit`: its own gates decide, or `None` to keep
/// walking up to its parent panel.
fn panel_decision(graph: &Graph, panel: &str, memo: &mut LoadMemo) -> Option<bool> {
    if let Some(decision) = memo.derived.panel_decisions.get(panel) {
        return *decision;
    }
    let summary = parent_summary(graph, panel, memo);
    let dwelling = summary.marked || summary.dwelling_lighting;
    let decision = if summary.any_lighting {
        Some(dwelling && !summary.other_lighting)
    } else if dwelling {
        Some(true)
    } else {
        None
    };
    memo.derived
        .panel_decisions
        .insert(panel.to_owned(), decision);
    decision
}

/// Resolves `in_dwelling_unit` from `start` up its panel chain, memoizing every panel on
/// the path so each node is walked once per graph state.
fn resolved_unit_panel(graph: &Graph, start: &str, memo: &mut LoadMemo) -> bool {
    if let Some(&answer) = memo.derived.unit_panels.get(start) {
        return answer;
    }
    let mut path: Vec<String> = Vec::new();
    let mut in_path: HashSet<String> = HashSet::new();
    let mut current = Some(start.to_owned());
    let mut answer = false;
    while let Some(id) = current {
        if let Some(&known) = memo.derived.unit_panels.get(&id) {
            answer = known;
            break;
        }
        if !in_path.insert(id.clone()) {
            answer = false;
            break;
        }
        if let Some(decision) = panel_decision(graph, &id, memo) {
            answer = decision;
            path.push(id);
            break;
        }
        path.push(id.clone());
        current = graph.get(&id).and_then(|node| node.parent_id.clone());
    }
    for id in path {
        memo.derived.unit_panels.insert(id, answer);
    }
    answer
}

/// Whether the panel has general lighting and every general lighting load on it is a
/// dwelling unit's or a hotel's: only then does 2.20.2.5(J)(1) count the panel's
/// receptacles in that lighting load. A lighting row with no occupancy known counts
/// against it, so the warning stays silent where heda cannot tell.
fn all_lighting_dwelling_or_hotel(graph: &Graph, node: &Node, memo: &mut LoadMemo) -> bool {
    let Some(parent) = node.parent_id.as_deref() else {
        return false;
    };
    let summary = parent_summary(graph, parent, memo);
    summary.any_lighting && summary.all_lighting_dwelling_or_hotel
}

/// What a circuit puts on each phase (3P-Y) or line pair (delta) of its supply, in the
/// supply's label order: all its VA on its own one; a three-phase circuit a third on
/// each, or a three-phase sub-panel its own VA on each (the split its panel's totals
/// add; heda's own split, the PEC sets none), to 0.01 VA. `None` on a single-phase supply.
fn phase_loads(supply: Supply, row: &LoadRow) -> Option<[Option<f64>; 3]> {
    if supply == Supply::OnePhase {
        return None;
    }
    let va = num::finite_or_zero(row.va);
    let labels = supply.labels();
    Some(if row.phase == phases::ALL_PHASES {
        let shares = split(supply, row.phase_va, row.pair_va).unwrap_or([va / 3.0; 3]);
        shares.map(|share| Some(num::round(share, 2)))
    } else {
        labels.map(|label| (row.phase == label).then_some(va))
    })
}

/// The circuits of a three-phase panel (or the root) as the balancer weighs them, by
/// their computed rows: VA, what they draw from, and a three-phase sub-panel's split.
pub fn balance_circuits(
    graph: &Graph,
    panel_id: &str,
    memo: &mut LoadMemo,
) -> (Supply, Vec<(String, LoadRow)>) {
    let supply = phases::supply_of(graph.get(panel_id));
    let rows = graph
        .children(panel_id)
        .map(|child| (child.id.clone(), load_row(graph, child, memo)))
        .collect();
    (supply, rows)
}

/// A circuit row's share of the balancer's input (`phases::BalanceCircuit`).
pub fn balance_circuit<'a>(
    id: &'a str,
    row: &'a LoadRow,
    supply: Supply,
) -> phases::BalanceCircuit<'a> {
    phases::BalanceCircuit {
        id,
        va: num::finite_or_zero(row.va),
        phase: &row.phase,
        split: split(supply, row.phase_va, row.pair_va),
    }
}

/// A panel's feeder: its `load` (2.15.1.2(A)(1), 4.30.2.4), the `ceiling` of a motor
/// feeder's breaker (4.30.5.2(A), 4.30.5.3), and what it adds to its own panel.
struct Feeder {
    load: f64,
    /// The calculated load, VA, of Article 2.20 Part III: the connected load less what the
    /// demand factors leave off, plus 4.30.2.4's 25 % of the largest motor (2.20.3.11), with
    /// no 125 % for continuous loads, which sizes conductors and devices (2.15.1.2(A)(1)).
    calculated_va: f64,
    ceiling: f64,
    share: FeederShare,
}

/// The extra a motor adds line by line: a motor on a phase (3P-Y) or line pair (delta)
/// adds its share only there, a three-phase motor a third on each, and each line takes
/// the share of the largest motor that supplies it by `key`, so no line depends on the
/// circuit numbers. `factor` is the extra over the motor's share (4.30.2.4(1): 0.25;
/// 4.30.5.2(A): its branch breaker's rating over its full-load current, less one).
/// `None` without a motor.
fn line_extra(
    supply: Supply,
    circuits: &[(&Node, &LoadRow)],
    pick: impl Fn(&FeederShare) -> [Option<Motor>; 3],
    key: impl Fn(&Motor) -> f64,
    factor: impl Fn(&Motor) -> f64,
) -> Option<CircuitTotal<'static>> {
    let largest = |covers: &dyn Fn(&Motor) -> bool| {
        circuits
            .iter()
            .flat_map(|(_, row)| pick(&row.feeder))
            .flatten()
            .filter(|m| covers(m))
            .fold(None, |best: Option<Motor>, m| match best {
                Some(top) if key(&top) >= key(&m) => Some(top),
                _ => Some(m),
            })
    };
    let motor = largest(&|_| true)?;
    let labels: &[&str] = match supply {
        Supply::OnePhase => {
            let extra = factor(&motor);
            let extra = if extra.is_finite() { extra } else { 0.0 };
            return Some(CircuitTotal {
                va: motor.va * extra,
                current: motor.current * extra,
                phase: motor.phase,
                split: None,
            });
        }
        Supply::Wye => &phases::PHASES,
        Supply::Delta => &phases::PAIRS,
    };
    let mut extra = [0.0; 3];
    for (index, label) in labels.iter().enumerate() {
        if let Some(m) = largest(&|m| m.phase == phases::ALL_PHASES || m.phase == *label) {
            let share = if m.phase == phases::ALL_PHASES {
                m.va / 3.0
            } else {
                m.va
            };
            let f = factor(&m);
            extra[index] = if f.is_finite() { share * f } else { 0.0 };
        }
    }
    Some(CircuitTotal {
        va: extra.iter().sum(),
        current: 0.0,
        phase: phases::ALL_PHASES,
        split: Some(extra),
    })
}

/// The circuits' feeder shares through the panel's own phase totals, plus 25 % more of
/// the highest full-load current on each line for the load (4.30.2.4(1)), and for the
/// ceiling the largest motor branch breaker in place of that motor's full-load current
/// (4.30.5.2(A); App. D Ex. D10). Two motors with the same largest rating count one of
/// them on a line.
fn feeder_load(panel: &Node, circuits: &[(&Node, &LoadRow)], unit_over_150: bool) -> Feeder {
    let supply = Supply::of(panel.panel_phase());
    let breaker = line_winners(supply, circuits, |share| share.largest_breaker, |m| m.at);
    // 2.20.3.23: a dwelling unit over 150 m² keeps its lighting at 100 %. Each occupant has
    // ready access to the devices protecting its own conductors (2.40.2.4(B)), so a panel
    // with its own dwelling lighting is one unit together with its sub-panels; dwelling
    // lighting only on sub-panels is theirs, separate units (an apartment feeder).
    let own = circuits
        .iter()
        .any(|(node, _)| dwelling_area(node).is_some());
    let unit_area: f64 = circuits
        .iter()
        .map(|(_, row)| row.feeder.dwelling_area)
        .sum();
    let dwelling = tables::LIGHTING_DEMAND_FACTORS
        .iter()
        .position(|(row, _)| *row == occupancies::DWELLING);
    let lightings: Vec<[Lighting; GROUPS]> = circuits
        .iter()
        .map(|(_, row)| {
            let mut lighting = row.feeder.lighting;
            if let Some(class) = dwelling.filter(|_| unit_over_150 || (own && unit_area > 150.0)) {
                lighting[class] = Lighting::default();
            }
            lighting
        })
        .collect();
    // Each group's demand factors on all of its loads below the panel (Table 2.20.3.3 on
    // the lighting of each occupancy, and so on): what they leave off each circuit's
    // share, in proportion, so the continuous part keeps its 125 %.
    let offs: [(f64, f64); GROUPS] = std::array::from_fn(|class| {
        let group = group_total(lightings.iter().map(|lighting| &lighting[class]));
        let off = if group.connected > 0.0 {
            1.0 - group_demand(class, &group) / group.connected
        } else {
            0.0
        };
        (off, group.connected)
    });
    let demand: Vec<CircuitTotal> = (0..GROUPS)
        .flat_map(|class| {
            let off = offs[class].0;
            circuits
                .iter()
                .zip(&lightings)
                .filter(move |(_, lighting)| off > 0.0 && lighting[class].connected > 0.0)
                .map(move |((_, row), lighting)| {
                    let part = lighting[class];
                    CircuitTotal {
                        va: -off * part.va,
                        current: -off * part.current,
                        phase: &row.phase,
                        split: split(supply, part.phase_va, part.pair_va)
                            .map(|shares| shares.map(|share| -off * share)),
                    }
                })
        })
        .collect();
    let total = |extra: Option<CircuitTotal>| {
        let mut parts: Vec<CircuitTotal> = circuits
            .iter()
            .map(|(_, row)| CircuitTotal {
                va: row.feeder.va,
                current: row.feeder.current,
                phase: &row.phase,
                split: split(supply, row.feeder.phase_va, row.feeder.pair_va),
            })
            .collect();
        parts.extend(extra);
        parts.extend(demand.iter().copied());
        phases::panel_totals(panel, &parts)
    };
    let extra = line_extra(
        supply,
        circuits,
        |share| share.largest_motor,
        |m| m.current,
        |_| 0.25,
    );
    let motor = line_winners(supply, circuits, |share| share.largest_motor, |m| m.current);
    let load = total(extra).current;
    // A motor of no full-load current (0 A in an opened file) has no breaker-over-current
    // factor: at/0 is infinity and 0 × infinity NaN, which would poison the ceiling.
    let ceiling = if breaker.iter().flatten().any(|m| m.current > 0.0) {
        total(line_extra(
            supply,
            circuits,
            |share| share.largest_breaker,
            |m| m.at,
            |m| {
                if m.current > 0.0 {
                    m.at / m.current - 1.0
                } else {
                    0.0
                }
            },
        ))
        .current
    } else {
        load
    };
    // What the panel passes up stays at 100 %: the feeder above takes the table again on
    // the lighting of all its panels together.
    let own = phases::panel_totals(
        panel,
        &circuits
            .iter()
            .map(|(_, row)| CircuitTotal {
                va: row.feeder.va,
                current: row.feeder.current,
                phase: &row.phase,
                split: split(supply, row.feeder.phase_va, row.feeder.pair_va),
            })
            .collect::<Vec<_>>(),
    );
    let lighting = std::array::from_fn(|class| {
        let parts: Vec<CircuitTotal> = circuits
            .iter()
            .zip(&lightings)
            .map(|((_, row), lighting)| {
                let part = lighting[class];
                CircuitTotal {
                    va: part.va,
                    current: part.current,
                    phase: &row.phase,
                    split: split(supply, part.phase_va, part.pair_va),
                }
            })
            .collect();
        let totals = phases::panel_totals(panel, &parts);
        Lighting {
            va: totals.va,
            current: totals.current,
            phase_va: totals.phase_va,
            pair_va: totals.pair_va,
            ..group_total(lightings.iter().map(|lighting| &lighting[class]))
        }
    });
    let calculated_va = circuits
        .iter()
        .map(|(_, row)| num::finite_or_zero(row.va))
        .sum::<f64>()
        - offs
            .iter()
            .filter(|(off, _)| *off > 0.0)
            .map(|(off, connected)| off * connected)
            .sum::<f64>()
        + extra.map_or(0.0, |e| e.va);
    Feeder {
        load,
        calculated_va,
        ceiling: ceiling.max(load),
        share: FeederShare {
            va: circuits.iter().fold(0.0, |va, (_, row)| va + row.feeder.va),
            current: own.current,
            largest_motor: motor,
            largest_breaker: breaker,
            others: circuits.iter().any(|(_, row)| row.feeder.others),
            phase_va: own.phase_va,
            pair_va: own.pair_va,
            lighting,
            dwelling_area: unit_area,
            fire_pump: circuits.iter().any(|(_, row)| row.feeder.fire_pump),
        },
    }
}

/// The floor area, m², of a dwelling general lighting row (2.20.3.23), `None` for any other.
pub(crate) fn dwelling_area(node: &Node) -> Option<f64> {
    let data = node.load_data.as_ref()?;
    (node.load_type() == Some(GENERAL_LIGHTING)
        && data.occupancy.as_deref() == Some(occupancies::DWELLING))
    .then(|| data.quantity.unwrap_or(0.0))
}

/// The highest strict ancestor of `node` with a dwelling general lighting child: the
/// unit root whose subtree area `dwelling_unit_over_150` sums. Memoized along the path.
fn top_dwelling_root(graph: &Graph, node_id: &str, memo: &mut LoadMemo) -> Option<String> {
    if let Some(cached) = memo.derived.top_dwelling_root.get(node_id) {
        return cached.clone();
    }
    let mut path: Vec<String> = Vec::new();
    let mut in_path: HashSet<String> = HashSet::new();
    let mut current = node_id.to_owned();
    let mut answer: Option<String>;
    let mut cycle = false;
    loop {
        if let Some(cached) = memo.derived.top_dwelling_root.get(&current) {
            answer = cached.clone();
            break;
        }
        if !in_path.insert(current.clone()) {
            cycle = true;
            answer = None;
            break;
        }
        let parent = graph
            .get(&current)
            .and_then(|node| node.parent_id.as_ref())
            .cloned();
        match parent {
            Some(parent) => {
                path.push(current);
                current = parent;
            }
            None => {
                memo.derived.top_dwelling_root.insert(current, None);
                answer = None;
                break;
            }
        }
    }
    if cycle {
        // A tampered file can loop a parent chain; walk it once, bounded by `seen`.
        let mut root = None;
        let mut seen = HashSet::new();
        let mut above = graph.get(node_id).and_then(|node| node.parent_id.clone());
        while let Some(id) = above {
            if !seen.insert(id.clone()) {
                break;
            }
            if graph
                .children(&id)
                .any(|child| dwelling_area(child).is_some())
            {
                root = Some(id.clone());
            }
            above = graph.get(&id).and_then(|node| node.parent_id.clone());
        }
        return root;
    }
    while let Some(id) = path.pop() {
        let top = match &answer {
            Some(top) => Some(top.clone()),
            None => {
                let parent = graph
                    .get(&id)
                    .and_then(|node| node.parent_id.as_deref())
                    .unwrap_or_default()
                    .to_owned();
                parent_summary(graph, &parent, memo)
                    .has_dwelling_area
                    .then_some(parent)
            }
        };
        memo.derived.top_dwelling_root.insert(id, top.clone());
        answer = top;
    }
    answer
}

/// Whether `panel` sits inside a dwelling unit over 150 m² (2.20.3.23): the highest panel
/// above it with its own dwelling general lighting is the unit's root (a unit's panel with
/// its sub-panels, 2.40.2.4(B)), and the unit's area is all the dwelling lighting in that
/// panel's subtree. The verdict then holds on every feeder inside the unit, not only the
/// root's.
fn dwelling_unit_over_150(graph: &Graph, panel: &Node, memo: &mut LoadMemo) -> bool {
    let Some(root) = top_dwelling_root(graph, &panel.id, memo) else {
        return false;
    };
    if let Some(&area) = memo.dwelling_areas.get(&root) {
        return area > 150.0;
    }
    let mut area = 0.0;
    let mut seen = HashSet::from([root.clone()]);
    let mut stack = vec![root.clone()];
    while let Some(id) = stack.pop() {
        for child in graph.children(&id) {
            if seen.insert(child.id.clone()) {
                area += dwelling_area(child).unwrap_or(0.0);
                stack.push(child.id.clone());
            }
        }
    }
    memo.dwelling_areas.insert(root, area);
    area > 150.0
}

/// The calculated load, VA, a source carries for `circuits` (each with its row): Article
/// 2.20's demand factors on all of them together and 25 % of the largest motor
/// (`Feeder::calculated_va`), as a feeder over them takes it. PEC 2017 7.2.1.4(B) sizes a
/// standby generator on it, and the service transformer carries it.
pub fn calculated_va(circuits: &[(&Node, &LoadRow)]) -> f64 {
    feeder_load(&Node::default(), circuits, false).calculated_va
}

/// The demand group (`GROUPS`) of a circuit's load, none where it is taken at 100 %:
/// - general lighting: the `tables::LIGHTING_DEMAND_FACTORS` row of its occupancy, none
///   for "All others" (a dwelling unit over 150 m², 2.20.3.23, is the feeder's to tell, by
///   all its rows, `feeder_load`);
/// - a household clothes dryer in a dwelling unit (2.20.3.15), or a cooking appliance in
///   a dwelling unit individually rated over 1.75 kW up to 27 kW (Table 2.20.3.16 and its
///   Notes 1, 2; Note 5's instructional-program permission is not modeled, so cooking
///   elsewhere counts at nameplate);
/// - a fastened-in-place appliance other than space heating in a dwelling (2.20.3.14; heda
///   marks no motor as one, so air-conditioning is never in it);
/// - a receptacle outlet outside a dwelling unit (2.20.3.5), the same test as
///   `load_warning`'s for 2.20.2.5(I).
// shortcut: 2.20.3.15's "twice the maximum number connected between any two phases" for
// single-phase dryers on a 3-phase 4-wire feeder is not applied: heda counts them all.
fn demand_group(graph: &Graph, node: &Node, memo: &mut LoadMemo) -> Option<usize> {
    let data = node.load_data.as_ref()?;
    let load_type = node.load_type()?;
    if load_type == GENERAL_LIGHTING {
        let occupancy = data.occupancy.as_deref()?;
        return tables::LIGHTING_DEMAND_FACTORS
            .iter()
            .position(|(row, _)| *row == occupancy);
    }
    if sizing::is_motor(Some(load_type)) {
        return None;
    }
    match data.appliance.as_deref() {
        Some(appliances::DRYER) => in_dwelling_unit(graph, node, memo).then_some(DRYERS),
        Some(appliances::COOKING) => {
            let rating = num::stored(data.varies.as_ref()).unwrap_or(0.0);
            (rating > 1750.0 && rating <= 27_000.0 && in_dwelling_unit(graph, node, memo))
                .then_some(COOKING)
        }
        Some(appliances::FIXED) => {
            (load_type != HEATING_EQUIPMENT && in_dwelling_unit(graph, node, memo)).then_some(FIXED)
        }
        _ => (load_type == CONVENIENCE_OUTLET && !in_dwelling(graph, node, memo))
            .then_some(RECEPTACLES),
    }
}

/// One demand group summed over a panel's circuits: its connected VA and appliances.
fn group_total<'a>(parts: impl Iterator<Item = &'a Lighting>) -> Lighting {
    parts.fold(Lighting::default(), |total, part| Lighting {
        connected: total.connected + part.connected,
        units: total.units + part.units,
        cooking: total.cooking + part.cooking,
        ..total
    })
}

/// The demand VA of a group's loads (`group_total`), by its rule.
fn group_demand(class: usize, group: &Lighting) -> f64 {
    match class {
        DRYERS => group.connected * tables::dryer_demand_factor(group.units),
        COOKING => group.cooking.demand().min(group.connected),
        // 2.20.3.14: 75 % of the nameplate load of four or more.
        FIXED if group.units >= 4.0 => group.connected * 0.75,
        FIXED => group.connected,
        RECEPTACLES => tables::receptacle_demand(group.connected),
        _ => lighting_demand(class, group.connected),
    }
}

/// Table 2.20.3.3 on `va` of general lighting of the row `class`: each band's factor on
/// the VA that falls in it.
fn lighting_demand(class: usize, va: f64) -> f64 {
    let (_, bands) = tables::LIGHTING_DEMAND_FACTORS[class];
    let mut below = 0.0;
    bands.iter().fold(0.0, |demand, &(up_to, factor)| {
        let band = (va.min(up_to) - below).max(0.0);
        below = up_to;
        demand + band * factor
    })
}

/// The motor each line of `supply` is served by at or below the circuits: the largest
/// by `key` among those supplying that line (a three-phase motor supplies every line).
/// What a panel passes up, so a feeder above adds its 25 % and caps its breaker line by
/// line (4.30.2.4(1), 4.30.5.2(A)) even when a sub-panel's largest motor is on another
/// line. A single-phase panel has one line: its largest motor overall, in the first slot.
fn line_winners(
    supply: Supply,
    circuits: &[(&Node, &LoadRow)],
    pick: impl Fn(&FeederShare) -> [Option<Motor>; 3],
    key: impl Fn(&Motor) -> f64,
) -> [Option<Motor>; 3] {
    let largest = |covers: &dyn Fn(&Motor) -> bool| {
        circuits
            .iter()
            .flat_map(|(_, row)| pick(&row.feeder))
            .flatten()
            .filter(|m| covers(m))
            .fold(None, |best: Option<Motor>, m| match best {
                Some(top) if key(&top) >= key(&m) => best,
                _ => Some(m),
            })
    };
    match supply {
        Supply::OnePhase => [largest(&|_| true), None, None],
        Supply::Wye | Supply::Delta => supply
            .labels()
            .map(|label| largest(&|m| m.phase == phases::ALL_PHASES || m.phase == label)),
    }
}

/// A three-phase sub-panel's VA per phase or line pair, when it matches the supply of the
/// panel above it (a mismatch is an error the panel reports; its VA is spread then).
fn split(supply: Supply, phase_va: Option<PhaseVa>, pair_va: Option<PairVa>) -> Option<[f64; 3]> {
    match supply {
        Supply::Wye => phase_va.map(|p| [p.A, p.B, p.C]),
        Supply::Delta => pair_va.map(|p| [p.AB, p.BC, p.CA]),
        Supply::OnePhase => None,
    }
}

/// The one branch circuit of a dwelling unit of at most 50 m² (the project's
/// `small_dwelling`): PEC 2017 2.10.1.11(C)(5) permits it a single 20 A circuit.
pub fn single_dwelling_circuit(graph: &Graph) -> Option<&Node> {
    let root = graph.root().filter(|root| {
        root.highest_unit_form
            .as_ref()
            .and_then(|f| f.small_dwelling)
            == Some(true)
    })?;
    let mut loads = graph.loads().filter(|node| node.id != root.id);
    let only = loads.next()?;
    if loads.next().is_some() {
        return None;
    }
    // Verify the one load is in the root's tree, not merely elsewhere in the graph.
    let mut seen = HashSet::new();
    let mut current = only;
    loop {
        let parent = current
            .parent_id
            .as_deref()
            .filter(|parent| !parent.is_empty())?;
        if parent == root.id {
            return Some(only);
        }
        if !seen.insert(parent) {
            return None;
        }
        current = graph.get(parent)?;
    }
}

/// The least rating of `panel`'s main when it is the service disconnecting means: the
/// first panel the utility service feeds. 2.30.6.11 lets every disconnect on the service
/// count toward `service_minimum_rating`, so this one makes up what the others lack, as
/// the next standard rating. 0 for any other panel.
fn service_minimum(graph: &Graph, panel: &Node, memo: &mut LoadMemo) -> f64 {
    let Some(supply_id) = panel.parent_id.as_deref() else {
        return 0.0;
    };
    let Some(supply) = graph.get(supply_id) else {
        return 0.0;
    };
    let first = match memo.derived.first_panels.get(supply_id) {
        Some(first) => first.clone(),
        None => {
            let first = graph
                .children(supply_id)
                .find(|child| child.panel_data.is_some())
                .map(|child| child.id.clone());
            memo.derived
                .first_panels
                .insert(supply_id.to_owned(), first.clone());
            first
        }
    };
    if first.as_deref() != Some(panel.id.as_str()) {
        return 0.0;
    }
    let minimum = match memo.derived.service_ratings.get(&supply.id) {
        Some(&rating) => rating,
        None => {
            let rating = service_minimum_rating(graph, supply);
            memo.derived
                .service_ratings
                .insert(supply.id.clone(), rating);
            rating
        }
    };
    let Some(minimum) = minimum else {
        return 0.0;
    };
    // Peek, don't clone: only `at` is read. Every `at` is a standard rating, 0, or a
    // positive override, so once the siblings already reach the minimum the rest
    // cannot change the answer.
    let mut others = 0.0;
    for child in graph
        .children(supply_id)
        .filter(|child| child.id != panel.id)
    {
        others += load_row_cow(graph, child, memo).at;
        if others >= minimum {
            return 0.0;
        }
    }
    let needed = minimum - others;
    if needed <= 0.0 {
        return 0.0;
    }
    crate::tables::STANDARD_AMPERE_RATINGS
        .into_iter()
        .find(|rating| *rating >= needed)
        .unwrap_or(0.0)
}

/// The least combined rating of the service disconnects on `supply`, none when it is not
/// the utility service. PEC 2017 2.30.6.10: 15 A for a single branch circuit, (A), or 20 A
/// for a dwelling on one, (B); 30 A for no more than two 2-wire branch circuits, (C); 60 A
/// otherwise, (D) and (E).
pub fn service_minimum_rating(graph: &Graph, supply: &Node) -> Option<f64> {
    let is_service = supply.node_type == "root"
        && supply.highest_unit_form.as_ref().and_then(|f| f.is_service) != Some(false);
    if !is_service {
        return None;
    }
    // The first root's loads are all its descendants in a well-formed project, so the
    // maintained load index answers this without walking the tree per panel row.
    let first_root = graph.root().is_some_and(|root| root.id == supply.id);
    let mut count = 0usize;
    let mut all_two = true;
    if first_root {
        for node in graph.loads().filter(|node| node.id != supply.id) {
            count += 1;
            if count > 2 {
                all_two = false;
                break;
            }
            all_two &= node.conductor_qty == Some(2.0);
        }
    } else {
        for node in graph
            .preorder_iter(supply)
            .filter(|node| node.load_data.is_some() && node.panel_data.is_none())
        {
            count += 1;
            if count > 2 {
                all_two = false;
                break;
            }
            all_two &= node.conductor_qty == Some(2.0);
        }
    }
    let form = supply.highest_unit_form.as_ref();
    Some(if count <= 1 {
        if form.and_then(|f| f.small_dwelling) == Some(true) {
            20.0
        } else {
            15.0
        }
    } else if count == 2 && all_two {
        30.0
    } else {
        60.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(va: f64, phase: &str) -> LoadRow {
        LoadRow {
            load_description: String::new(),
            voltage: 230.0,
            phase: phase.to_owned(),
            va,
            at: 20.0,
            current: 0.0,
            current_exact: 0.0,
            conductor_size: 3.5,
            egc_size: sizing::Egc::Size(3.5),
            conduit_size: sizing::Conduit::Size(15.0),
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
            feeder: FeederShare::default(),
            feeder_load: None,
        }
    }

    #[test]
    fn single_phase_va_sits_on_its_own_phase_or_pair_only() {
        assert_eq!(
            phase_loads(Supply::Wye, &row(1_840.0, "B")),
            Some([None, Some(1_840.0), None])
        );
        assert_eq!(
            phase_loads(Supply::Delta, &row(2_300.0, "BC")),
            Some([None, Some(2_300.0), None])
        );
        assert_eq!(phase_loads(Supply::OnePhase, &row(1_840.0, "A")), None);
    }

    /// A three-phase load splits evenly: D6's 6-kVA package ACU as 2 000 VA a phase
    /// (heda's split; D6 totals the panel).
    #[test]
    fn three_phase_va_splits_evenly() {
        assert_eq!(
            phase_loads(Supply::Wye, &row(6_000.0, "ABC")),
            Some([Some(2_000.0); 3])
        );
    }

    /// A three-phase sub-panel's feeder carries its own phase loads (heda's split).
    #[test]
    fn a_three_phase_sub_panel_shows_its_own_split() {
        let wye = LoadRow {
            phase_va: Some(PhaseVa {
                A: 11_960.0,
                B: 8_320.0,
                C: 0.0,
            }),
            ..row(20_280.0, "ABC")
        };
        assert_eq!(
            phase_loads(Supply::Wye, &wye),
            Some([Some(11_960.0), Some(8_320.0), Some(0.0)])
        );
        // A wye sub-panel on a delta panel has no line-pair split: a third each.
        assert_eq!(phase_loads(Supply::Delta, &wye), Some([Some(6_760.0); 3]));
        let delta = LoadRow {
            pair_va: Some(PairVa {
                AB: 100.0,
                BC: 300.0,
                CA: 500.0,
            }),
            ..row(900.0, "ABC")
        };
        assert_eq!(
            phase_loads(Supply::Delta, &delta),
            Some([Some(100.0), Some(300.0), Some(500.0)])
        );
    }

    /// PEC 2017 Table 2.20.3.3, dwelling units: 3000 at 100 %, 3001 to 120 000 at 35 %,
    /// the remainder at 25 %.
    #[test]
    fn table_2_20_3_3_takes_each_band_at_its_factor() {
        let dwelling = 0;
        assert_eq!(lighting_demand(dwelling, 2_000.0), 2_000.0);
        // 3000 + 117 000 × 35 % + 10 000 × 25 % = 3000 + 40 950 + 2500.
        assert!((lighting_demand(dwelling, 130_000.0) - 46_450.0).abs() < 1e-6);
        // Warehouses: 12 500 at 100 % + 7500 × 50 % = 16 250.
        assert!((lighting_demand(1, 20_000.0) - 16_250.0).abs() < 1e-6);
    }

    #[test]
    fn shares_round_to_hundredths() {
        assert_eq!(
            phase_loads(Supply::Wye, &row(1_000.0, "ABC")),
            Some([Some(333.33); 3])
        );
    }
}
