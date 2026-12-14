//! Breaker, conductor, conduit and EGC sizing of one circuit, ported from
//! `src/lib/utils/computations/index.ts`.

use crate::model::load_types::*;
use crate::model::motor_types::*;
use crate::num;
use crate::tables::*;
use serde::Serialize;

// PEC 2017 App. D Ex. D6 6.3 and D14 step 9.4 use 1.732 for √3.
pub const SQRT_3: f64 = 1.732;
// PEC 2017 2.20.1.5(A) and App. D Ex. D6/D8: 400Y/230 V, three-phase 4-wire.
pub const WYE_LINE_VOLTAGE: f64 = 400.0;
pub const WYE_PHASE_VOLTAGE: f64 = 230.0;
// PEC 2017 2.20.1.5(A) and App. D Ex. D14/D15: 230 V, three-phase 3-wire, which heda
// models as delta (the PEC does not name the connection).
pub const DELTA_LINE_VOLTAGE: f64 = 230.0;

/// Load types with the same VA formula, which also size their conductor on the breaker rating.
const COMMON_LOAD_TYPES: [&str; 5] = [
    LIGHTING_LOAD,
    CONVENIENCE_OUTLET,
    GENERAL_LIGHTING,
    HEATING_EQUIPMENT,
    THREE_P_EQUIPMENT,
];

/// Motor load types of either phase, for motor-specific sizing and fault contribution.
pub const MOTOR_LOAD_TYPES: [&str; 4] = [
    ONE_P_MOTOR_HORSE_POWER,
    ONE_P_MOTOR_RATED_CURRENT,
    THREE_P_MOTOR_HORSE_POWER,
    THREE_P_MOTOR_RATED_CURRENT,
];

/// Three-phase loads, line to line: 400 V on a 400Y/230 V system (PEC 2017 App. D
/// Ex. D6), 230 V on a delta one (D14); motors per Table 4.30.14.4 at that voltage.
pub const THREE_PHASE_LOAD_TYPES: [&str; 3] = [
    THREE_P_MOTOR_HORSE_POWER,
    THREE_P_MOTOR_RATED_CURRENT,
    THREE_P_EQUIPMENT,
];

/// What a circuit's conductor is sized for: a load of some type, a panel's main
/// (`'Main'` in the app), or motors on one circuit, a motor branch circuit or a main that
/// feeds motors (sized on their 4.30.2.4 load, which `current` then holds). `Unspecified`
/// is a node without a load type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sizing<'a> {
    Load(&'a str),
    Main,
    MotorFeeder,
    Unspecified,
}

impl<'a> Sizing<'a> {
    pub fn of(load_type: Option<&'a str>) -> Self {
        load_type.map_or(Sizing::Unspecified, Sizing::Load)
    }

    fn is_motor(self) -> bool {
        matches!(self, Sizing::Load(t) if is_motor(Some(t)))
    }

    /// Whether the conductor is sized on the breaker rating rather than on its load: every
    /// circuit but a motor's or a motor feeder's (Table 2.40.1.4(G) lets Article 4.30
    /// breakers exceed the conductor).
    pub fn sizes_on_trip(self) -> bool {
        !self.is_motor() && self != Sizing::MotorFeeder
    }
}

/// A conduit size, or why there is none (shown as text in the table).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Conduit {
    Size(f64),
    Text(&'static str),
}

/// An EGC size (mm²), or `"error"` past PEC 2017 Table 2.50.6.13.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Egc {
    Size(f64),
    Error,
}

impl Serialize for Egc {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Egc::Size(size) => serializer.serialize_f64(*size),
            Egc::Error => serializer.serialize_str("error"),
        }
    }
}

/// The ambient a raceway or cable is corrected for: PEC 2017 3.10.2.6(B)(3)(c) adds 33 °C
/// in direct sunlight less than 23 mm above a roof. Its exception exempts XHHW-2, which
/// heda's conductor insulations do not include; the solar dc wiring leaves the box off for it.
pub fn rooftop_ambient(ambient: f64, near_roof: Option<bool>) -> f64 {
    if near_roof == Some(true) {
        ambient + 33.0
    } else {
        ambient
    }
}

/// Volt-amperes of a load. Common loads are quantity × unit VA; three-phase motors
/// are 1.732 × line voltage × full-load current (PEC 2017 App. D Ex. D6 6.3, at
/// 400 V on wye and 230 V on delta); other types (single-phase motors) are
/// quantity × 230 V × current. Motor VA is to the hundredth (6 720.16 VA, not the float
/// product 6 720.159999999999).
pub fn volt_ampere(load_type: Option<&str>, quantity: f64, varies: f64, line_voltage: f64) -> f64 {
    let is = |types: &[&str]| load_type.is_some_and(|t| types.contains(&t));
    if is(&COMMON_LOAD_TYPES) {
        quantity * varies
    } else if is(&[THREE_P_MOTOR_HORSE_POWER, THREE_P_MOTOR_RATED_CURRENT]) {
        num::round(quantity * SQRT_3 * line_voltage * varies, 2)
    } else {
        num::round(quantity * 230.0 * varies, 2)
    }
}

/// The dwelling-unit circuits PEC 2017 2.10.1.11(C)(1)–(4) requires at 20 A.
pub const DWELLING_CIRCUITS: [&str; 4] = ["small_appliance", "laundry", "bathroom", "garage"];

/// The largest overload relay rating for a motor, PEC 2017 4.30.3.2(A)(1) (and (B)(1) for
/// 1 hp or less, automatically started): 125 % of the nameplate full-load current when the
/// nameplate marks a service factor of 1.15 or more or a temperature rise of 40 °C or less,
/// else 115 %. Whole amperes, rounded down, as App. D Ex. D9 9.3 gives "39 Amperes
/// (Maximum)" for 31.6 A × 1.25.
pub fn overload_rating(nameplate_current: f64, marked: bool) -> f64 {
    let percent = if marked { 125.0 } else { 115.0 };
    num::snap(nameplate_current * percent / 100.0).floor()
}

/// A source's rated output current (a transformer's secondary, a generator's nameplate): kVA × 1000 ÷ 230 V on a one-phase supply,
/// ÷ (line voltage × 1.732) on a three-phase one (400 V wye, 230 V delta).
pub fn rated_current(kva: f64, phase: Option<&str>) -> Option<f64> {
    use crate::model::phases::*;
    let volts = match phase? {
        ONE_PHASE => WYE_PHASE_VOLTAGE,
        THREE_PHASE_WYE => WYE_LINE_VOLTAGE * SQRT_3,
        THREE_PHASE_DELTA => DELTA_LINE_VOLTAGE * SQRT_3,
        _ => return None,
    };
    Some(kva * 1000.0 / volts)
}

/// The least ampacity of a generator's conductors to its first overcurrent device, PEC
/// 2017 4.45.1.13(A): 115 % of its nameplate current (generators of 600 V or less).
pub fn generator_conductor_ampacity(rated_current: f64) -> f64 {
    num::snap(rated_current * 1.15)
}

/// The largest secondary overcurrent protection a transformer allows on its secondary of
/// 1000 V or less, for its rated secondary `current`.
///
/// Primary over 1000 V (`primary_over_1000_v`), PEC 2017 Table 4.50.1.3(A): 125 %, and by
/// Note 1 the next higher standard rating where 125 % is none.
///
/// Primary 1000 V or less, Table 4.50.1.3(B), primary and secondary protection: 125 % of
/// the rated secondary current from 9 A up, else 167 %, taken down to a standard rating.
/// Note 1's next higher rating is attached to the primary-only 125 %; the secondary cell
/// cites Note 3, the thermal-overload note, which allows no next-higher rating. By Note 2
/// it caps the total of up to six service disconnects.
///
/// Under 15 A the device can only be a fuse of 2.40.1.6(A)'s fuse-only ratings (1, 3, 6,
/// 10 A). None below 1 A, or past the table.
pub fn transformer_secondary_ocpd(current: f64, primary_over_1000_v: bool) -> Option<f64> {
    let small_fuses = FUSE_ONLY_RATINGS.into_iter().filter(|r| *r < 15.0);
    if primary_over_1000_v {
        let required = num::snap(current * 1.25);
        return small_fuses
            .chain(STANDARD_AMPERE_RATINGS)
            .find(|rating| *rating >= required);
    }
    let percent = if current >= 9.0 { 125.0 } else { 167.0 };
    let limit = num::snap(current * percent / 100.0);
    STANDARD_AMPERE_RATINGS
        .into_iter()
        .rev()
        .chain(small_fuses.rev())
        .find(|rating| *rating <= limit)
}

/// Breaker multiplier on a branch circuit's load current; None for an unknown load type.
/// Motors: Table 4.30.4.2, inverse time breaker 250 %. Fixed space heating is a continuous
/// load whatever the load says (4.24.1.3(B)), so 125 % (2.10.2.3(A)). Any other load:
/// 125 % when continuous, 100 % when not (2.10.2.3(A)).
pub fn load_factor(load_type: Option<&str>, continuous: bool) -> Option<f64> {
    let by_duty = if continuous { 1.25 } else { 1.0 };
    match load_type.filter(|t| !t.is_empty()) {
        None => Some(by_duty),
        Some(HEATING_EQUIPMENT) => Some(1.25),
        Some(LIGHTING_LOAD | CONVENIENCE_OUTLET | GENERAL_LIGHTING | THREE_P_EQUIPMENT) => {
            Some(by_duty)
        }
        Some(t) if MOTOR_LOAD_TYPES.contains(&t) => Some(2.5),
        Some(_) => None,
    }
}

/// PEC 2017 2.10.2.1: "The rating for other than individual branch circuits shall be 15,
/// 20, 30, 40, and 50 amperes."
pub const MULTIOUTLET_RATINGS: [f64; 5] = [15.0, 20.0, 30.0, 40.0, 50.0];

/// The largest rating of a branch circuit supplying `outlets` outlets of `load_type`, when
/// it is a multioutlet one: 50 A (2.10.2.1; over 50 A no lighting, 2.10.2.6(D)), or 30 A
/// for fixed space heating (4.24.1.3(A); heda takes no infrared heating's 50 A). A load in
/// VA/m² is always on multioutlet circuits (2.10.1.11(B)). None for an individual circuit.
// shortcut: the 2.10.2.1 Exception (over 50 A nonlighting on industrial premises) and
// three-phase equipment rows of several units are not limited; add an input if needed.
fn multioutlet_limit(load_type: Option<&str>, outlets: f64) -> Option<f64> {
    match load_type? {
        GENERAL_LIGHTING => Some(50.0),
        LIGHTING_LOAD | CONVENIENCE_OUTLET if outlets >= 2.0 => Some(50.0),
        HEATING_EQUIPMENT if outlets >= 2.0 => Some(30.0),
        _ => None,
    }
}

/// Whether a branch circuit supplying `outlets` outlets of `load_type` is a multioutlet one
/// (`multioutlet_limit`).
pub fn is_multioutlet(load_type: Option<&str>, outlets: f64) -> bool {
    multioutlet_limit(load_type, outlets).is_some()
}

/// A branch circuit's breaker: its current times `load_factor`, up to the next standard
/// rating of PEC 2017 Table 2.40.1.6(A) (15 A at the least), or of 2.10.2.1's multioutlet
/// ratings when `outlets` make it one, up to its `multioutlet_limit`. A dwelling circuit of
/// 2.10.1.11(C) is 20 A. 0 when the load needs more, as when the current is past the table.
pub fn ampere_trip(
    current: f64,
    load_type: Option<&str>,
    continuous: bool,
    dwelling_circuit: bool,
    outlets: f64,
) -> f64 {
    let calculated_at = current * load_factor(load_type, continuous).unwrap_or(f64::NAN);
    if dwelling_circuit {
        return if calculated_at <= 20.0 { 20.0 } else { 0.0 };
    }
    match multioutlet_limit(load_type, outlets) {
        Some(limit) => MULTIOUTLET_RATINGS
            .into_iter()
            .find(|rating| calculated_at <= *rating && *rating <= limit)
            .unwrap_or(0.0),
        None => next_rating(calculated_at),
    }
}

/// What a multioutlet branch circuit rated `at` (0: none fits) needs said: past its
/// `multioutlet_limit`, the load is split over circuits of 20 A (30 A for heating); a
/// lighting circuit over 20 A needs heavy-duty lampholders and may not be in a dwelling
/// unit (2.10.2.6(B), (C); 2.10.2.4(A)), else the same 20 A split. None otherwise.
pub fn multioutlet_warning(
    load_type: Option<&str>,
    outlets: f64,
    current: f64,
    continuous: bool,
    at: f64,
) -> Option<String> {
    let limit = multioutlet_limit(load_type, outlets)?;
    let heating = load_type == Some(HEATING_EQUIPMENT);
    let lighting = matches!(load_type, Some(LIGHTING_LOAD | GENERAL_LIGHTING));
    let split_at = if heating { 30.0 } else { 20.0 };
    let calculated_at = current * load_factor(load_type, continuous)?;
    let circuits = (calculated_at / split_at - 1e-9).ceil();
    let split = format!("{circuits} circuits of {split_at} A");
    let rule = if heating {
        "4.24.1.3(A)"
    } else if load_type == Some(GENERAL_LIGHTING) {
        "2.10.1.11(B), 2.10.2.1"
    } else {
        "2.10.2.1, 2.10.2.6(D)"
    };
    if at <= 0.0 || at > limit {
        Some(format!("A branch circuit with two or more outlets is {limit} A at most (PEC 2017 {rule}): split this load over at least {split}"))
    } else if lighting && at > 20.0 {
        Some(format!("A {at} A lighting circuit needs heavy-duty lampholders and is not permitted in a dwelling unit (PEC 2017 2.10.2.6(B), (C)); else split this load over {split} (2.10.1.11(B))"))
    } else {
        None
    }
}

/// Whether a load type is a motor's.
pub fn is_motor(load_type: Option<&str>) -> bool {
    load_type.is_some_and(|t| MOTOR_LOAD_TYPES.contains(&t))
}

/// A panel main's breaker from its feeder `load` (2.15.1.3: the noncontinuous load plus
/// 125 % of the continuous, with 4.30.2.4's motor load) and the `ceiling` a motor feeder
/// may not exceed (4.30.5.2(A), 4.30.5.3: the other loads, plus the largest motor branch
/// breaker and the other motors' full-load currents); without motors the two are equal.
/// The largest standard rating between them (App. D Ex. D10: 131 A gives 125 A), else the
/// next one up from the load; a feeder of motors only (`motor_only`) instead takes the
/// largest at or below its ceiling, 4.30.5.2(A) being "not greater than" with no
/// next-higher exception. 0 past the table.
pub fn feeder_trip(load: f64, ceiling: f64, motor_only: bool) -> f64 {
    let (load, ceiling) = (num::snap(load), num::snap(ceiling));
    let largest = |above: f64| {
        STANDARD_AMPERE_RATINGS
            .into_iter()
            .rev()
            .find(|rating| *rating <= ceiling && *rating >= above)
    };
    match largest(load) {
        Some(rating) => rating,
        None if motor_only => largest(0.0).unwrap_or(0.0),
        None => next_rating(load),
    }
}

/// The load of `motors` motors of full-load current `current` each on one circuit, PEC
/// 2017 4.30.2.4: 125 % of one plus 100 % of the others.
pub fn motor_group_load(current: f64, motors: f64) -> f64 {
    current * (motors + 0.25)
}

/// PEC 2017 Table 4.30.4.2 (PDF p.379), inverse time breaker column: 150 % of full-load
/// current for a wound-rotor motor, 200 % for a low-torque, low-speed synchronous motor
/// starting unloaded (footnote 3), 250 % for every other AC motor.
pub fn inverse_time_factor(motor_type: Option<&str>) -> f64 {
    match motor_type {
        Some(WOUND_ROTOR) => 1.5,
        Some(LOW_SPEED_SYNCHRONOUS) => 2.0,
        _ => 2.5,
    }
}

/// Whether a motor of `motor_type` is marked design B, C or D, whose conductors rated 75 °C
/// or more may terminate at their 75 °C ampacity (PEC 2017 1.10.1.15(C)(1)(a)(4)).
pub fn has_design_letter(motor_type: Option<&str>) -> bool {
    matches!(
        motor_type,
        Some(DESIGN_B | DESIGN_B_ENERGY_EFFICIENT | DESIGN_C | DESIGN_D)
    )
}

/// The inverse time breaker of `motors` motors of full-load current `current` each on one
/// branch circuit (one motor alike): at most the Table 4.30.4.2 rating of one (by
/// `inverse_time_factor`) or the next standard rating up (4.30.4.2(C)(1) Exception No. 1),
/// plus the others' full-load currents (4.30.4.3(C)(4)); the largest standard rating within
/// that and not below their 4.30.2.4 load, as a motor feeder's. 0 past the table.
pub fn motor_trip(current: f64, motors: f64, motor_type: Option<&str>) -> f64 {
    let one = next_rating(current * inverse_time_factor(motor_type));
    if one == 0.0 {
        return 0.0;
    }
    let ceiling = one + current * (motors - 1.0);
    feeder_trip(motor_group_load(current, motors), ceiling, true)
}

/// PEC 2017 4.40.3.2(A) (PDF p. 400, printed 377): a hermetic refrigerant motor-compressor's
/// branch breaker, the largest standard rating not over 175 % of its rated-load current
/// `current`, and by its Exception not required below 15 A.
// shortcut: `motors` compressors on one circuit add the others' rated-load currents, as
// 4.30.4.3(C)(4) does for motors; 4.40.3.2(B) equipment of several compressors is the engineer's.
pub fn compressor_trip(current: f64, motors: f64) -> f64 {
    largest_rating((current * 1.75).max(15.0) + current * (motors - 1.0)).unwrap_or(0.0)
}

/// PEC 2017 6.30.2.2(A) (PDF p. 643, printed 619): an arc welder's breaker, the largest
/// standard rating not over 200 % of its I1max `current`; where none is (under 7.5 A), the
/// next higher standard rating its lead-in permits.
pub fn welder_trip(current: f64) -> f64 {
    largest_rating(current * 2.0).unwrap_or_else(|| next_rating(current * 2.0))
}

/// The most an arc welder's breaker may be: 200 % of `current`, its I1max (6.30.2.2(A)) or
/// its conductors' ampacity ((B)), or the next higher standard rating where that is not one
/// (the 6.30.2.2 lead-in).
pub fn welder_limit(current: f64) -> f64 {
    let limit = current * 2.0;
    match next_rating(limit) {
        // Past Table 2.40.1.6(A): 200 % itself.
        0.0 => limit,
        rating => rating,
    }
}

/// The largest standard rating of Table 2.40.1.6(A) at or below `limit` (snapped).
fn largest_rating(limit: f64) -> Option<f64> {
    let limit = num::snap(limit);
    STANDARD_AMPERE_RATINGS
        .into_iter()
        .rev()
        .find(|rating| *rating <= limit)
}

/// The most a hermetic motor-compressor's breaker may be: 225 % of its rated-load
/// current `current` per compressor, with the 15 A Exception floor (4.40.3.2(A)).
pub fn compressor_limit(current: f64, motors: f64) -> f64 {
    num::round((current * 2.25).max(15.0) + current * (motors - 1.0), 2)
}

/// What PEC 2017 4.40.3.2(A) asks of a motor-compressor breaker of `at` (`compressor_trip`):
/// 225 % of the rated-load current is its ceiling where 175 % does not carry the starting
/// current, the Exception's 15 A floor applying to the ceiling as to the 175 % rule;
/// past it, an error.
pub fn compressor_breaker_note(at: f64, current: f64, motors: f64) -> String {
    let ceiling = compressor_limit(current, motors);
    let current = num::round(current, 2);
    if at > ceiling + 1e-9 {
        format!("A breaker on a {current} A motor-compressor may not exceed 225 % of its rated-load current (PEC 2017 4.40.3.2(A)): {ceiling} A at most")
    } else {
        format!("PEC 2017 4.40.3.2(A): 175 % of the {current} A rated-load current; only where that does not carry the starting current, up to 225 %, {ceiling} A at most")
    }
}

/// Why an inverse time breaker of `at` is past what PEC 2017 4.30.4.2(C)(1) allows
/// `motors` motors of full-load current `current` each, else `None`: for one of them
/// Table 4.30.4.2's rating (`inverse_time_factor`) or the next standard rating up
/// (Exception No. 1), or, increased for starting, 400 % of a full-load current of 100 A or
/// less and 300 % above (Exception No. 2(c)); plus the others' full-load currents
/// (4.30.4.3(C)(4)).
pub fn motor_breaker_error(
    at: f64,
    current: f64,
    motors: f64,
    motor_type: Option<&str>,
) -> Option<String> {
    let percent = if current <= 100.0 { 400.0 } else { 300.0 };
    let others = current * (motors - 1.0);
    let table = next_rating(current * inverse_time_factor(motor_type));
    let limit = (current * percent / 100.0).max(table) + others;
    let group = if motors > 1.0 {
        ", plus the other motors' full-load currents (4.30.4.3(C)(4))"
    } else {
        ""
    };
    (at > limit + 1e-9).then(|| {
        format!("An inverse time breaker on a {} A motor may not exceed {percent} % of its full-load current (PEC 2017 4.30.4.2(C)(1) Exception No. 2(c)){group}: {} A at most", num::round(current, 2), num::round(limit, 2))
    })
}

/// Why a breaker of `at` does not protect conductors of `size` mm² whose allowable
/// ampacity is `ampacity` (all sets), else `None`. PEC 2017 2.40.1.4: at their ampacity;
/// (B) the next standard rating up, to 800 A, unless `no_next_up` names the clause that
/// denies it (a multioutlet circuit supplying receptacles, (B)(1); a household cooking
/// appliance's, 2.10.2.2(A)(3); transformer secondary conductors, 2.40.2.1(C)); (C) over 800 A no less ampacity than the rating; (D)
/// small copper conductors at most `SMALL_CONDUCTOR_PROTECTION`. Motor circuits are not
/// checked here: Table 2.40.1.4(G) sends them to Article 4.30.
pub fn protection_error(
    at: f64,
    size: f64,
    ampacity: Option<f64>,
    no_next_up: Option<&str>,
) -> Option<String> {
    if let Some(limit) = lookup(&SMALL_CONDUCTOR_PROTECTION, size).filter(|limit| at > **limit) {
        return Some(format!("A {size} mm² copper conductor is protected at {limit} A at most (PEC 2017 2.40.1.4(D))"));
    }
    let ampacity = ampacity?;
    if at <= ampacity {
        return None;
    }
    if at > 800.0 {
        return Some(format!("Over 800 A the conductors' ampacity, {ampacity} A, must be at least the {at} A rating (PEC 2017 2.40.1.4(C))"));
    }
    let rule = match no_next_up {
        None if at <= next_rating(ampacity) => return None,
        None => "2.40.1.4(B): only the next standard rating above it".to_owned(),
        Some(clause) => format!("{clause}: no next size up"),
    };
    Some(format!(
        "The {at} A breaker does not protect conductors of {ampacity} A ampacity (PEC 2017 {rule})"
    ))
}

/// The smallest standard rating of Table 2.40.1.6(A) at or above `at`; 0 past the table.
/// `at` is snapped first: a wye current is VA ÷ (400 × 1.732), so 250 % of 14 A comes out a
/// hair above 35 A and would otherwise take 40 A.
pub fn next_rating(at: f64) -> f64 {
    let at = num::snap(at);
    STANDARD_AMPERE_RATINGS
        .into_iter()
        .find(|rating| at <= *rating)
        .unwrap_or(0.0)
}

/// A conductor's temperature rating: its column in PEC 2017 Table 3.10.2.6(B)(16) and
/// Table 3.10.2.6(B)(2)(a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rating {
    C60,
    C75,
    C90,
}

impl Rating {
    /// By the type columns of Table 3.10.2.6(B)(16): TW 60 °C, THWN 75 °C, THHN and THWN-2
    /// 90 °C. Anything else is heda's default conductor, THHN.
    pub fn of(insulation: Option<&str>) -> Self {
        match insulation {
            Some("TW-Cu") => Rating::C60,
            Some("THWN-Cu") => Rating::C75,
            _ => Rating::C90,
        }
    }

    fn column(self) -> usize {
        self as usize
    }

    /// The rating in degrees Celsius, its Table 3.10.2.6(B)(16) column.
    pub fn degrees(self) -> u8 {
        match self {
            Rating::C60 => 60,
            Rating::C75 => 75,
            Rating::C90 => 90,
        }
    }
}

/// PEC 2017 1.10.1.15(C)(1)(a)/(b): circuits of 100 A or less take the 60 °C termination
/// column, over 100 A the 75 °C one, which a 60 °C (TW) conductor cannot meet.
pub const TW_BARRED_OVER_A: f64 = 100.0;

/// Why a conductor of `insulation` may not run in a raceway on a rooftop (`near_roof`), else
/// `None`. PEC 2017 3.0.1.9: the interior of a raceway in a wet location abovegrade is a wet
/// location, and a rooftop in sunlight is "exposed to weather" (Article 1.1, "Location,
/// Wet"); 3.10.2.1(C) then lists TW, THWN and THWN-2 among heda's insulations, while Table
/// 3.10.3.1(A) gives THHN (heda's default) dry and damp locations only.
// shortcut: only the near_roof flag marks a rooftop raceway; one 23 mm or more above the
// roof, or another wet location, is the engineer's to choose the insulation for.
pub fn wet_location_error(insulation: Option<&str>, near_roof: Option<bool>) -> Option<String> {
    let wet_rated = matches!(insulation, Some("TW-Cu" | "THWN-Cu" | "THWN-2-Cu"));
    (near_roof == Some(true) && !wet_rated).then(|| {
        "THHN is for dry and damp locations: a rooftop raceway's interior is a wet location (PEC 2017 3.0.1.9), so use THWN or THWN-2 (3.10.2.1(C))".to_owned()
    })
}

/// Inputs shared by the conductor sizing helpers.
#[derive(Debug, Clone, Copy)]
pub struct ConductorInput<'a> {
    pub sets: f64,
    pub qty: f64,
    pub ambient_temp: f64,
    pub sizing: Sizing<'a>,
    pub at: f64,
    pub current: f64,
    pub rating: Rating,
    /// A motor branch circuit of a design B, C or D motor (`has_design_letter`).
    pub design_letter: bool,
    /// Whether a circuit sized on its breaker takes PEC 2017 2.40.1.4(B)'s next standard
    /// rating up: its conductor then carries `current`, the load's required ampacity, and
    /// the breaker is at most the rating next above that ampacity. Not on a multioutlet
    /// circuit, whose conductors carry the circuit rating (2.10.2.2(A)(2), Table 2.10.2.7).
    pub next_up: bool,
    /// Whether a 4-wire circuit's neutral carries current, its load being mostly nonlinear
    /// (PEC 2017 3.10.2.6(B)(5)(c)).
    pub nonlinear_neutral: bool,
}

/// PEC 2017 3.10.2.1(H)(1): conductors may run in parallel only in sizes 50 mm² and larger
/// (Exception No. 1, control and instrument circuits, is not a circuit heda sizes).
pub const MIN_PARALLEL_SIZE: f64 = 50.0;

/// Why `size` cannot be the conductor of `sets` sets in parallel (3.10.2.1(H)(1)), else `None`.
pub fn parallel_error(sets: f64, size: f64) -> Option<String> {
    (sets > 1.0 && size > 0.0 && size < MIN_PARALLEL_SIZE).then(|| {
        format!("Conductors in parallel must be {MIN_PARALLEL_SIZE} mm² or larger (PEC 2017 3.10.2.1(H)(1)): use one set or a larger size")
    })
}

/// The smallest conductor (mm²) of PEC 2017 Table 3.10.2.6(B)(16) that meets both checks
/// of App. D Ex. D21, the terminations and the conditions of use, for the current each set
/// carries; -1 when none does (more sets are needed, or the insulation cannot take the
/// ambient) or a circuit sized on its breaker has none. The table starts at 2.0 mm², the smallest conductor PEC 2017 Table 3.10.3.3(A)
/// allows, which 4.30.2.2(G) also sets for motors; sets in parallel start at 50 mm².
pub fn conductor_size(input: ConductorInput) -> f64 {
    // A circuit without a breaker (ampere_trip's 0) has nothing protecting a conductor
    // (2.40.1.4), so none is sized until the load is split or the breaker set.
    if input.sizing.sizes_on_trip() && num::positive(Some(input.at)).is_none() {
        return -1.0;
    }
    // Snapped, as the ampacities below: 170 A × 0.7 is 118.99999999999999, not 119.
    let required = num::snap(required_ampacity(input) / input.sets);
    let adjustment = adjustment_factor(current_carrying(input));
    let size = COPPER_AMPACITIES
        .iter()
        .map(|(size, _)| *size)
        .filter(|size| parallel_error(input.sets, *size).is_none())
        .find(|size| {
            let termination =
                termination_ampacity(*size, input.rating, input.at, input.design_letter);
            let corrected = corrected_ampacity(*size, input.rating, input.ambient_temp, adjustment);
            let (Some(termination), Some(corrected)) = (termination, corrected) else {
                return false;
            };
            num::snap(termination) >= required
                && num::snap(corrected) >= required
                && !(input.next_up
                    && input.sizing.sizes_on_trip()
                    && protection_error(
                        input.at,
                        *size,
                        Some(termination.min(corrected) * input.sets),
                        None,
                    )
                    .is_some())
        });
    size.unwrap_or(-1.0)
}

/// Why `conductor_size` found no conductor (its -1), else `None` where there is no breaker
/// to size on (the breaker's own warning says why). In order: no Table 3.10.2.6(B)(2)(a)
/// factor for the insulation at the ambient, rooftop adder included; a TW conductor over
/// 100 A (1.10.1.15(C)(1)(b) takes 75 °C terminations); else no size of Table
/// 3.10.2.6(B)(16) carries the current on this many sets.
pub fn conductor_refusal(input: ConductorInput) -> Option<String> {
    if input.sizing.sizes_on_trip() && num::positive(Some(input.at)).is_none() {
        return None;
    }
    let (largest, _) = *COPPER_AMPACITIES.last()?;
    if corrected_ampacity(largest, input.rating, input.ambient_temp, 1.0).is_none() {
        return Some(format!(
            "PEC 2017 Table 3.10.2.6(B)(2)(a) has no correction factor for this insulation at a {} °C ambient (3.10.2.6(B)(3)(c)'s rooftop 33 °C included): use a conductor of a higher temperature rating or another route",
            num::round(input.ambient_temp, 2)
        ));
    }
    if termination_ampacity(largest, input.rating, input.at, input.design_letter).is_none() {
        return Some("Over 100 A the terminations are rated 75 °C (PEC 2017 1.10.1.15(C)(1)(b)): a 60 °C TW conductor fits no size".to_owned());
    }
    let required = required_ampacity(input);
    // Sized on its breaker past the load (2.40.1.4 with next rating up allowed): no
    // conductor is refused for failing to carry the load, which is small, but for
    // failing to be protected at the breaker's rating. Name the breaker, not the load.
    if input.sizing.sizes_on_trip() && input.at > required {
        return Some(format!(
            "No conductor of PEC 2017 Table 3.10.2.6(B)(16) carries the {} A of load protected by a {} A breaker on {} set(s), its largest being {largest} mm²: lower the breaker or run more sets in parallel (3.10.2.1(H))",
            num::round(required, 2),
            num::round(input.at, 2),
            input.sets
        ));
    }
    Some(format!(
        "No conductor of PEC 2017 Table 3.10.2.6(B)(16) carries {} A on {} set(s), its largest being {largest} mm²: run more sets in parallel (3.10.2.1(H))",
        num::round(required, 2),
        input.sets
    ))
}

/// Why no breaker of PEC 2017 Table 2.40.1.6(A) is sized (`at` 0) where no other rule
/// refused it: the load needs more than its last standard rating.
pub fn breaker_refusal(at: f64) -> Option<String> {
    let last = STANDARD_AMPERE_RATINGS.last()?;
    (at <= 0.0).then(|| {
        format!("The load needs a breaker past {last} A, the last standard rating of PEC 2017 Table 2.40.1.6(A): split the load or enter the breaker")
    })
}

/// The allowable ampacity of `size` as installed, every set together: the lower of the
/// termination limit (1.10.1.15(C)) and the corrected ampacity (3.10.2.6(B)), the two
/// checks `conductor_size` sizes on, to 0.01 A. PEC 2017 1.3.2.1(G)(3)(d) has the one-line
/// diagram show it over the design load current. `None` where either check has no value
/// (no listed size, a TW conductor over 100 A, an ambient past the table).
pub fn allowable_ampacity(size: f64, input: ConductorInput) -> Option<f64> {
    let adjustment = adjustment_factor(current_carrying(input));
    let termination = termination_ampacity(size, input.rating, input.at, input.design_letter)?;
    let corrected = corrected_ampacity(size, input.rating, input.ambient_temp, adjustment)?;
    let total = termination.min(corrected) * input.sets;
    (total > 0.0).then(|| num::round(total, 2))
}

/// The ampacity the conductor needs: 125 % of a motor's full-load current (4.30.2.2), a
/// motor feeder's 4.30.2.4 load, a circuit's load where 2.40.1.4(B) lets the breaker be
/// the next rating up (`next_up`, checked in `conductor_size`), else the breaker rating,
/// which then protects the conductor at its ampacity (2.40.1.4).
fn required_ampacity(input: ConductorInput) -> f64 {
    match input.sizing {
        Sizing::MotorFeeder => input.current,
        sizing if sizing.sizes_on_trip() && input.next_up => input.current,
        sizing if sizing.sizes_on_trip() => input.at,
        _ => 1.25 * input.current,
    }
}

/// PEC 2017 3.10.2.6(B): the Table 3.10.2.6(B)(16) ampacity at the conductor's own
/// temperature rating, times the ambient correction of Table 3.10.2.6(B)(2)(a) and the
/// adjustment of Table 3.10.2.6(B)(3)(a); `None` where the table has no factor.
pub fn corrected_ampacity(
    size: f64,
    rating: Rating,
    ambient_temp: f64,
    adjustment: f64,
) -> Option<f64> {
    let (_, factors) = AMBIENT_CORRECTION_FACTORS
        .iter()
        .find(|(up_to, _)| ambient_temp <= *up_to)?;
    Some(ampacity(size, rating)? * factors[rating.column()]? * adjustment)
}

/// PEC 2017 1.10.1.15(C)(1): what the terminations allow, uncorrected, which 3.10.2.6(B)
/// caps the corrected ampacity at. Circuits of 100 A or less take the 60 °C column, (a);
/// over 100 A the 75 °C one, (b), which admits only conductors rated 75 °C or more, so a
/// TW conductor fits no size there (`None`). A `design_letter` motor's conductors rated
/// 75 °C or more take the 75 °C column at 100 A or less too, (a)(4).
///
/// 1.10.1.15(C) is the printed heading ("Electrical Connections", PDF pp. 44-45, printed
/// 21-22); the PEC's own cross-references (1.10.1.15(C)(1), 3.10.2.6(A) FPNs, the index)
/// still call it 1.10.1.14(C), the NEC-derived number.
pub fn termination_ampacity(
    size: f64,
    rating: Rating,
    at: f64,
    design_letter: bool,
) -> Option<f64> {
    if at <= TW_BARRED_OVER_A && !(design_letter && rating >= Rating::C75) {
        ampacity(size, Rating::C60)
    } else if rating >= Rating::C75 {
        ampacity(size, Rating::C75)
    } else {
        None
    }
}

/// Table 3.10.2.6(B)(16) ampacity of a listed size; `None` for any other.
fn ampacity(size: f64, rating: Rating) -> Option<f64> {
    lookup(&COPPER_AMPACITIES, size).map(|columns| columns[rating.column()])
}

/// Current-carrying conductors in the raceway, which holds every set of the circuit (the
/// one conduit heda sizes for it): not the neutral of a three-phase 4-wire wye circuit,
/// which carries only the unbalanced current (PEC 2017 3.10.2.6(B)(5)(a)) unless its load
/// is mostly nonlinear ((B)(5)(c)), nor the EGC, which is not in `qty` ((B)(6)).
fn current_carrying(input: ConductorInput) -> f64 {
    let qty = if input.qty == 4.0 && !input.nonlinear_neutral {
        3.0
    } else {
        input.qty
    };
    input.sets * qty
}

/// PEC 2017 Table 3.10.2.6(B)(3)(a) (PDF p. 195 (printed 172)): adjustment factors for
/// more than three current-carrying conductors in a raceway.
pub fn adjustment_factor(conductors: f64) -> f64 {
    if conductors <= 3.0 {
        1.0
    } else if conductors <= 6.0 {
        0.8
    } else if conductors <= 9.0 {
        0.7
    } else if conductors <= 20.0 {
        0.5
    } else if conductors <= 30.0 {
        0.45
    } else if conductors <= 40.0 {
        0.4
    } else {
        0.35
    }
}

/// PEC 2017 Table 2.50.6.13 EGC for a breaker rating; -1 when there is none.
pub fn egc_size(at: f64) -> Egc {
    if at <= 0.0 {
        return Egc::Size(-1.0);
    }
    match AMPERE_TRIP_TO_COPPER.iter().find(|(above, _)| at > *above) {
        Some((_, Some(size))) => Egc::Size(*size),
        Some((_, None)) => Egc::Error,
        None => Egc::Size(-1.0),
    }
}

/// PEC 2017 Table 2.50.3.17: the copper grounding electrode conductor for the largest
/// copper ungrounded service-entrance conductor or equivalent area (`area`, mm²).
/// None without a conductor.
pub fn gec_size(area: f64) -> Option<f64> {
    if area.is_nan() || area <= 0.0 {
        return None;
    }
    Some(
        GEC_COPPER
            .iter()
            .find(|(up_to, _)| area <= *up_to)
            .map_or(GEC_COPPER_OVER_500, |(_, gec)| *gec),
    )
}

/// PEC 2017 2.50.2.9(D)(1) and Table 2.50.5.13(C)(1): the copper main or system bonding
/// jumper for the largest copper ungrounded conductor or equivalent area (`area`, mm²).
/// Over 500 mm², Note 1: at least 12½ % of `area`; heda takes it up to a standard size of
/// Table 3.10.2.6(B)(16) (Note 1 names no size), or past the table's 500 mm² the 12½ %
/// itself, and never more than `area`. None without a conductor.
pub fn bonding_jumper_size(area: f64) -> Option<f64> {
    if area.is_nan() || area <= 0.0 {
        return None;
    }
    if let Some((_, jumper)) = BONDING_JUMPER_COPPER
        .iter()
        .find(|(up_to, _)| area <= *up_to)
    {
        return Some(*jumper);
    }
    let least = area * 0.125;
    Some(
        COPPER_AMPACITIES
            .iter()
            .map(|(size, _)| *size)
            .find(|size| *size >= least - 1e-9)
            .unwrap_or(least)
            .min(area),
    )
}

/// PEC 2017 2.50.6.13(B): where the ungrounded conductors are increased from the minimum
/// size that carries the load (`minimum`) to `conductor`, a wire-type EGC grows by the same
/// ratio of area from its Table 2.50.6.13 size (`table`), to the next standard size of
/// Table 3.10.2.6(B)(16). Otherwise, the table size. 2.50.6.13(A) never requires it
/// larger than the circuit conductors, motor circuits included ((D)(1)).
pub fn egc_increased(table: f64, conductor: f64, minimum: f64) -> f64 {
    if !(table > 0.0 && minimum > 0.0 && conductor > minimum) {
        return if table > 0.0 && conductor > 0.0 {
            table.min(conductor)
        } else {
            table
        };
    }
    let area = table * conductor / minimum;
    COPPER_AMPACITIES
        .iter()
        .map(|(size, _)| *size)
        .find(|size| *size >= area - 1e-9)
        .unwrap_or(conductor)
        .min(conductor)
}

/// Smallest conduit whose PEC 2017 Table 10.1.1.1 fill area holds `conductors` THHN (or
/// TW, for a 60 °C-rated conductor) conductors of `conductor_size` and the `egc` (size,
/// rating) beside them; -1 when none of Table 10.1.1.4's sizes does. Note 3 counts the EGC
/// with its actual area (Table 10.1.1.5), and Note 7's rounding holds only for conductors
/// all of one area (Note 6: else the areas add up). An EGC size the table lacks counts as
/// one more phase conductor.
pub fn conduit_size(
    conductor_size: f64,
    conductors: f64,
    rating: Rating,
    egc: Option<(f64, Rating)>,
) -> Conduit {
    if conductor_size > 530.0 {
        return Conduit::Text("Error");
    }
    let Some(area) = conductor_area(conductor_size, rating) else {
        return Conduit::Text("Invalid conductor size");
    };
    let egc_area = egc.map(|(size, rating)| conductor_area(size, rating).unwrap_or(area));
    let total = conductors + f64::from(u8::from(egc_area.is_some()));
    CONDUIT_FILL_AREAS
        .iter()
        .find(|(_, one, two, over_two)| {
            let fill = if total == 1.0 {
                *one
            } else if total == 2.0 {
                *two
            } else {
                *over_two
            };
            match egc_area {
                Some(egc_area) if egc_area != area => conductors * area + egc_area <= fill + 1e-9,
                _ => max_conductors_in_area(fill, area) >= total,
            }
        })
        .map_or(Conduit::Size(-1.0), |(size, ..)| Conduit::Size(*size))
}

/// Table 10.1.1.5's area of a conductor: TW for a 60 °C rating, else THHN/THWN/THWN-2.
fn conductor_area(size: f64, rating: Rating) -> Option<f64> {
    let areas: &[(f64, f64)] = if rating == Rating::C60 {
        &TW_CONDUCTOR_AREAS
    } else {
        &THHN_CONDUCTOR_AREAS
    };
    lookup(areas, size).copied()
}

/// PEC 2017 Ch. 10 Note 7: a fractional count of 0.8 or more rounds up to the next whole conductor.
pub fn max_conductors_in_area(fill_area: f64, conductor_area: f64) -> f64 {
    // + 0.2 lifts x.8 and above to the next whole number; 1e-9 absorbs float error (48 / 10 → 4.7999…).
    (fill_area / conductor_area + 0.2 + 1e-9).floor()
}

/// A stored override, which leaves the computed value in place when 0 or absent.
pub fn overridden(value: Option<f64>) -> Option<f64> {
    num::positive(value)
}
