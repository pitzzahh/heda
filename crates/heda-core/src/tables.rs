//! PEC 2017 Part 1 table data used by the calculations, ported from
//! `src/lib/constants.ts` value for value. Each table names its source; every value
//! was checked against the rendered page images (the PDF text layer is corrupt in places).

/// PEC 2017 Table 2.20.2.3 (PDF p. 77 (printed 54)): the general lighting unit load of each
/// occupancy, VA/m², as `(occupancy, label, unit_load)`; 2.20.2.3 makes it "the minimum
/// lighting load". The last three rows are areas in any of the occupancies but dwelling
/// units.
pub const GENERAL_LIGHTING_UNIT_LOADS: [(&str, &str, f64); 20] = [
    ("armories", "Armories and auditoriums", 8.0),
    ("banks", "Banks", 28.0),
    ("barber_shops", "Barber shops and beauty parlors", 24.0),
    ("churches", "Churches", 8.0),
    ("clubs", "Clubs", 16.0),
    ("courtrooms", "Court rooms", 16.0),
    ("dwelling", "Dwelling units", 24.0),
    ("commercial_garages", "Garages, commercial (storage)", 4.0),
    ("hospitals", "Hospitals", 16.0),
    (
        "hotels",
        "Hotels and motels, including apartment houses without provision for cooking by tenants",
        16.0,
    ),
    (
        "industrial_loft",
        "Industrial commercial (loft) buildings",
        16.0,
    ),
    ("lodge_rooms", "Lodge rooms", 12.0),
    ("offices", "Office buildings", 28.0),
    ("restaurants", "Restaurants", 16.0),
    ("schools", "Schools", 24.0),
    ("stores", "Stores", 24.0),
    ("warehouses", "Warehouses (storage)", 2.0),
    ("assembly_halls", "Assembly halls and auditoriums", 8.0),
    ("halls", "Halls, corridors, closets, stairways", 4.0),
    ("storage_spaces", "Storage spaces", 2.0),
];

/// PEC 2017 Table 2.20.3.3 (PDF p. 79 (printed 56)): lighting load demand factors, as
/// `(occupancy, [(up_to_va, factor)])`, each band applying to the VA up to its bound past
/// the band before. "All others" take 100 % and are not listed.
// shortcut: footnote * bars the hospital (40 %, 20 %) and hotel/motel (50 %, 40 %, 30 %) rows where all lighting is used at once (operating rooms, ballrooms, dining rooms) and heda has no per-area flag, so they stay at 100 %; add one if users ask.
pub const LIGHTING_DEMAND_FACTORS: [(&str, &[(f64, f64)]); 2] = [
    (
        "dwelling",
        &[(3_000.0, 1.0), (120_000.0, 0.35), (f64::INFINITY, 0.25)],
    ),
    ("warehouses", &[(12_500.0, 1.0), (f64::INFINITY, 0.5)]),
];

/// PEC 2017 Table 2.40.1.6(A) (PDF p. 109 (printed 86)): standard ampere ratings for fuses
/// and inverse time circuit breakers.
pub const STANDARD_AMPERE_RATINGS: [f64; 37] = [
    15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0, 125.0,
    150.0, 175.0, 200.0, 225.0, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 600.0, 700.0, 800.0,
    1000.0, 1200.0, 1600.0, 2000.0, 2500.0, 3000.0, 4000.0, 5000.0, 6000.0,
];

/// PEC 2017 2.40.1.6(A): "Additional standard ampere ratings for fuses shall be 1, 3, 6,
/// 10, and 601." (PDF p. 108 (printed 85).)
pub const FUSE_ONLY_RATINGS: [f64; 5] = [1.0, 3.0, 6.0, 10.0, 601.0];

/// PEC 2017 Table 3.10.2.6(B)(16), copper (PDF p. 197 (printed 174)): allowable ampacity at
/// 30 °C ambient, not more than three current-carrying conductors, as `(size_mm2, [60 °C,
/// 75 °C, 90 °C])`.
pub const COPPER_AMPACITIES: [(f64, [f64; 3]); 21] = [
    (2.0, [15.0, 20.0, 25.0]),
    (3.5, [20.0, 25.0, 30.0]),
    (5.5, [30.0, 35.0, 40.0]),
    (8.0, [40.0, 50.0, 55.0]),
    (14.0, [55.0, 65.0, 75.0]),
    (22.0, [70.0, 85.0, 95.0]),
    (30.0, [85.0, 100.0, 115.0]),
    (38.0, [100.0, 115.0, 130.0]),
    (50.0, [115.0, 140.0, 150.0]),
    (60.0, [130.0, 155.0, 170.0]),
    (80.0, [155.0, 190.0, 205.0]),
    (100.0, [185.0, 220.0, 240.0]),
    (125.0, [210.0, 255.0, 285.0]),
    (150.0, [240.0, 285.0, 320.0]),
    (175.0, [260.0, 305.0, 345.0]),
    (200.0, [275.0, 325.0, 360.0]),
    (250.0, [315.0, 375.0, 425.0]),
    (325.0, [370.0, 435.0, 490.0]),
    (375.0, [395.0, 470.0, 530.0]),
    (400.0, [400.0, 480.0, 535.0]),
    (500.0, [445.0, 530.0, 595.0]),
];

/// PEC 2017 2.40.1.4(D)(3), (5), (7) (PDF p. 107 (printed 84)): the largest overcurrent
/// protection of small copper conductors, mm² to amperes, after the ampacity corrections.
pub const SMALL_CONDUCTOR_PROTECTION: [(f64, f64); 3] = [(2.0, 15.0), (3.5, 20.0), (5.5, 30.0)];

/// A dash in Table 3.10.2.6(B)(2)(a): the conductor may not be used at that ambient.
const NO_FACTOR: Option<f64> = None;

/// PEC 2017 Table 3.10.2.6(B)(2)(a) (PDF p. 193 (printed 170)): ambient temperature
/// correction factors based on 30 °C, as `(up_to_celsius, [60 °C, 75 °C, 90 °C])`; past
/// 85 °C no conductor qualifies.
pub const AMBIENT_CORRECTION_FACTORS: [(f64, [Option<f64>; 3]); 16] = [
    (10.0, [Some(1.29), Some(1.2), Some(1.15)]),
    (15.0, [Some(1.22), Some(1.15), Some(1.12)]),
    (20.0, [Some(1.15), Some(1.11), Some(1.08)]),
    (25.0, [Some(1.08), Some(1.05), Some(1.04)]),
    (30.0, [Some(1.0), Some(1.0), Some(1.0)]),
    (35.0, [Some(0.91), Some(0.94), Some(0.96)]),
    (40.0, [Some(0.82), Some(0.88), Some(0.91)]),
    (45.0, [Some(0.71), Some(0.82), Some(0.87)]),
    (50.0, [Some(0.58), Some(0.75), Some(0.82)]),
    (55.0, [Some(0.41), Some(0.67), Some(0.76)]),
    (60.0, [NO_FACTOR, Some(0.58), Some(0.71)]),
    (65.0, [NO_FACTOR, Some(0.47), Some(0.65)]),
    (70.0, [NO_FACTOR, Some(0.33), Some(0.58)]),
    (75.0, [NO_FACTOR, NO_FACTOR, Some(0.5)]),
    (80.0, [NO_FACTOR, NO_FACTOR, Some(0.41)]),
    (85.0, [NO_FACTOR, NO_FACTOR, Some(0.29)]),
];

/// PEC 2017 Table 2.50.6.13 (PDF p. 147 (printed 124)): minimum copper equipment grounding
/// conductor (mm²) by overcurrent device rating, as `(above_amperes, size)`; `None` past
/// the table.
pub const AMPERE_TRIP_TO_COPPER: [(f64, Option<f64>); 19] = [
    (6000.0, None),
    (5000.0, Some(400.0)),
    (4000.0, Some(375.0)),
    (3000.0, Some(250.0)),
    (2500.0, Some(200.0)),
    (2000.0, Some(175.0)),
    (1600.0, Some(125.0)),
    (1200.0, Some(100.0)),
    (1000.0, Some(80.0)),
    (800.0, Some(60.0)),
    (600.0, Some(50.0)),
    (500.0, Some(38.0)),
    (300.0, Some(30.0)),
    (200.0, Some(22.0)),
    (100.0, Some(14.0)),
    (60.0, Some(8.0)),
    (20.0, Some(5.5)),
    (15.0, Some(3.5)),
    (0.0, Some(2.0)),
];

/// PEC 2017 Table 2.50.3.17 (PDF p. 136 (printed 113)): copper grounding electrode
/// conductor (mm²) by the largest copper ungrounded service-entrance conductor or
/// equivalent area for parallel conductors, as `(up_to_mm2, gec_mm2)`; over 500 mm² it is
/// 80 mm².
pub const GEC_COPPER: [(f64, f64); 6] = [
    (30.0, 8.0),
    (50.0, 14.0),
    (80.0, 22.0),
    (175.0, 30.0),
    (325.0, 50.0),
    (500.0, 60.0),
];
pub const GEC_COPPER_OVER_500: f64 = 80.0;

/// PEC 2017 Table 2.50.5.13(C)(1) (PDF p. 140 (printed 117)): copper grounded conductor,
/// main, system and supply-side bonding jumper (mm²) by the largest copper ungrounded
/// conductor or equivalent area for parallel conductors, as `(up_to_mm2, jumper_mm2)`. Over
/// 500 mm², Note 1: 12½ % of that area, never more than the conductors.
pub const BONDING_JUMPER_COPPER: [(f64, f64); 6] = [
    (30.0, 8.0),
    (50.0, 14.0),
    (80.0, 22.0),
    (175.0, 30.0),
    (325.0, 50.0),
    (500.0, 60.0),
];

/// The conduit columns of PEC 2017 Ch. 10 Table 10.1.1.9, read from a node's free-text
/// conduit type: steel, aluminum, else PVC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conduit {
    Pvc,
    Aluminum,
    Steel,
}

impl Conduit {
    pub fn of(conduit_type: Option<&str>) -> Self {
        let conduit = conduit_type.unwrap_or("");
        if contains_ascii_case_insensitive(conduit, b"steel") {
            Self::Steel
        } else if contains_ascii_case_insensitive(conduit, b"alum") {
            Self::Aluminum
        } else {
            Self::Pvc
        }
    }
}

/// Whether `haystack` contains the ASCII `needle`, ignoring ASCII case, without
/// allocating a lowercased copy. The needles are ASCII, and ASCII bytes never occur
/// inside a multi-byte UTF-8 sequence, so this is the same search on the raw bytes.
fn contains_ascii_case_insensitive(haystack: &str, needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

/// PEC 2017 Ch. 10 Table 10.1.1.9 (PDF p. 967 (printed 942)): effective Z at 0.85 PF,
/// uncoated copper, ohms to neutral per 305 m (Note 2: an approximation of R·cosθ + X·sinθ
/// for voltage drop), as `(size_mm2, [PVC, aluminum, steel conduit])`.
pub const EFFECTIVE_Z: [(f64, [f64; 3]); 21] = [
    (2.0, [2.7, 2.7, 2.7]),
    (3.5, [1.7, 1.7, 1.7]),
    (5.5, [1.1, 1.1, 1.1]),
    (8.0, [0.69, 0.69, 0.7]),
    (14.0, [0.44, 0.45, 0.45]),
    (22.0, [0.29, 0.29, 0.3]),
    (30.0, [0.19, 0.19, 0.2]),
    (38.0, [0.16, 0.16, 0.16]),
    (50.0, [0.13, 0.13, 0.13]),
    (60.0, [0.11, 0.11, 0.11]),
    (80.0, [0.088, 0.092, 0.094]),
    (100.0, [0.074, 0.078, 0.08]),
    (125.0, [0.066, 0.07, 0.073]),
    (150.0, [0.059, 0.063, 0.065]),
    (175.0, [0.053, 0.058, 0.06]),
    (200.0, [0.049, 0.053, 0.056]),
    (250.0, [0.043, 0.048, 0.05]),
    (325.0, [0.04, 0.044, 0.047]),
    (375.0, [0.036, 0.04, 0.043]),
    (400.0, [0.036, 0.04, 0.043]),
    (500.0, [0.032, 0.036, 0.04]),
];

/// The effective Z of `size` in `conduit`'s column of Table 10.1.1.9.
pub fn effective_z(size: f64, conduit: Conduit) -> Option<f64> {
    lookup(&EFFECTIVE_Z, size).map(|row| row[conduit as usize])
}

/// Table 10.1.1.9's resistance and reactance of `size` in `conduit`, ohms to neutral per
/// 305 m, as `(R, XL)`; None for a size the table does not list.
pub fn resistance_reactance(size: f64, conduit: Conduit) -> Option<(f64, f64)> {
    let row = lookup(&CONDUCTOR_RESISTANCE_REACTANCE, size)?;
    Some(match conduit {
        Conduit::Steel => (row.r_steel, row.xl_steel),
        Conduit::Aluminum => (row.r_aluminum, row.xl),
        Conduit::Pvc => (row.r_pvc, row.xl),
    })
}

/// The power factor of Table 10.1.1.9's own effective-Z column (its Note 2).
pub const TABLE_POWER_FACTOR: f64 = 0.85;

/// The effective Z of `size` in `conduit` at a circuit power factor `pf`: Table 10.1.1.9
/// Note 2, "Ze = R × PF + XL sin[arccos(PF)]" from the table's R and XL. The table's own
/// column is that at 0.85, so `pf` of 0.85 (or none) reads the column.
pub fn effective_z_at(size: f64, conduit: Conduit, pf: Option<f64>) -> Option<f64> {
    match pf.filter(|pf| *pf > 0.0 && *pf <= 1.0 && *pf != TABLE_POWER_FACTOR) {
        Some(pf) => {
            let (r, x) = resistance_reactance(size, conduit)?;
            Some(r * pf + x * pf.acos().sin())
        }
        None => effective_z(size, conduit),
    }
}

/// One row of PEC 2017 Ch. 10 Table 10.1.1.9, ohms to neutral per 305 m.
pub struct ResistanceReactance {
    pub xl: f64,
    pub xl_steel: f64,
    pub r_pvc: f64,
    pub r_aluminum: f64,
    pub r_steel: f64,
}

const fn rx(
    xl: f64,
    xl_steel: f64,
    r_pvc: f64,
    r_aluminum: f64,
    r_steel: f64,
) -> ResistanceReactance {
    ResistanceReactance {
        xl,
        xl_steel,
        r_pvc,
        r_aluminum,
        r_steel,
    }
}

/// PEC 2017 Ch. 10 Table 10.1.1.9 (PDF p. 967 (printed 942)): AC resistance and reactance
/// of 600 V cables, 3-phase, 60 Hz, 75°C, three single conductors in conduit, uncoated
/// copper. `r_aluminum` is the copper resistance in aluminum conduit.
// shortcut: copper columns only; add the aluminum conductor columns when aluminum conductors are supported.
pub const CONDUCTOR_RESISTANCE_REACTANCE: [(f64, ResistanceReactance); 21] = [
    (2.0, rx(0.058, 0.073, 3.1, 3.1, 3.1)),
    (3.5, rx(0.054, 0.068, 2.0, 2.0, 2.0)),
    (5.5, rx(0.05, 0.063, 1.2, 1.2, 1.2)),
    (8.0, rx(0.052, 0.065, 0.78, 0.78, 0.78)),
    (14.0, rx(0.051, 0.064, 0.49, 0.49, 0.49)),
    (22.0, rx(0.048, 0.06, 0.31, 0.31, 0.31)),
    (30.0, rx(0.045, 0.057, 0.19, 0.2, 0.2)),
    (38.0, rx(0.046, 0.057, 0.15, 0.16, 0.16)),
    (50.0, rx(0.044, 0.055, 0.12, 0.13, 0.12)),
    (60.0, rx(0.043, 0.054, 0.1, 0.1, 0.1)),
    (80.0, rx(0.042, 0.052, 0.077, 0.082, 0.079)),
    (100.0, rx(0.041, 0.051, 0.062, 0.067, 0.063)),
    (125.0, rx(0.041, 0.052, 0.052, 0.057, 0.054)),
    (150.0, rx(0.041, 0.051, 0.044, 0.049, 0.045)),
    (175.0, rx(0.04, 0.05, 0.038, 0.043, 0.039)),
    (200.0, rx(0.04, 0.049, 0.033, 0.038, 0.035)),
    (250.0, rx(0.039, 0.048, 0.027, 0.032, 0.029)),
    (325.0, rx(0.039, 0.048, 0.023, 0.028, 0.025)),
    (375.0, rx(0.038, 0.048, 0.019, 0.024, 0.021)),
    (400.0, rx(0.038, 0.048, 0.019, 0.024, 0.021)),
    (500.0, rx(0.037, 0.046, 0.015, 0.019, 0.018)),
];

/// PEC 2017 Appendix H (PDF p. 1107 (printed 1081)), arc-flash hazard risk categories and
/// PPE ratings, as `(category, upper bound of the incident energy in cal/cm², minimum PPE
/// rating in cal/cm², clothing required)`. Each range is open below and closed above
/// (1.2 < E ≤ 4), category 0 being 0 ≤ E ≤ 1.2; the table ends at 100 cal/cm².
pub const ARC_FLASH_PPE_CATEGORIES: [(u8, f64, Option<f64>, &str); 6] = [
    (0, 1.2, None, "4.5 - 14.0 oz/yd² untreated cotton"),
    (1, 4.0, Some(4.0), "Flame retardant (FR) shirt and pants"),
    (2, 8.0, Some(8.0), "Cotton underclothing plus FR shirt and pants"),
    (
        3,
        25.0,
        Some(25.0),
        "Cotton underclothing plus FR shirt, pants, overalls or equivalent",
    ),
    (
        4,
        40.0,
        Some(40.0),
        "Cotton underclothing plus FR shirt, pants, plus double layer switching coat and pants or equivalent",
    ),
    (
        5,
        100.0,
        Some(100.0),
        "Cotton underclothing plus FR shirt, pants, plus multi-layer switching suit or equivalent",
    ),
];

/// PEC 2017 2.40.7.4(C): only breakers rated other than 5 000 A must show their
/// interrupting rating, so a breaker with none entered is taken as 5 kA.
pub const UNMARKED_BREAKER_INTERRUPTING_RATING_KA: f64 = 5.0;

/// Average induction motor impedance, 0.25 pu on the motor's own kVA: an IEEE Std 141 value,
/// not a PEC clause, which PEC 2017 App. D Ex. D14 step 8 adopts (its footnote, PDF p. 1080,
/// printed 1054).
pub const MOTOR_IMPEDANCE_PU: f64 = 0.25;

/// PEC 2017 Ch. 10 Table 10.1.1.4, Article 3.52 Rigid PVC Conduit, Schedule 80 (PDF p. 959
/// (printed 934)): raceway size (mm) and the area (mm²) Table 10.1.1.1 allows for 1
/// conductor (53 %), 2 (31 %) and over 2 (40 %), as `(size, one, two, over_two)`. The
/// table's "2 Wires" column header misprints 53 %; its areas, and Table 10.1.1.1, are 31 %,
/// which heda uses.
pub const CONDUIT_FILL_AREAS: [(f64, f64, f64, f64); 12] = [
    (15.0, 75.0, 44.0, 56.0),
    (20.0, 139.0, 82.0, 105.0),
    (25.0, 236.0, 138.0, 178.0),
    (32.0, 424.0, 248.0, 320.0),
    (40.0, 585.0, 342.0, 442.0),
    (50.0, 983.0, 575.0, 742.0),
    (65.0, 1410.0, 825.0, 1064.0),
    (80.0, 2200.0, 1287.0, 1660.0),
    (90.0, 2972.0, 1738.0, 2243.0),
    (100.0, 3852.0, 2253.0, 2907.0),
    (130.0, 6105.0, 3571.0, 4607.0),
    (150.0, 8752.0, 5119.0, 6605.0),
];

/// PEC 2017 Ch. 10 Table 10.1.1.5 (PDF pp. 962-963 (printed 937-938)): approximate area
/// (mm²) of THHN/THWN/THWN-2 conductors.
// shortcut: the table lists no THHN 175 or 400 mm², so those take the next larger listed
// size (200, 500); replace with the manufacturer's dimensions if heda ever records them (Note 10).
pub const THHN_CONDUCTOR_AREAS: [(f64, f64); 21] = [
    (2.0, 6.2),
    (3.5, 8.6),
    (5.5, 13.9),
    (8.0, 23.8),
    (14.0, 33.2),
    (22.0, 52.8),
    (30.0, 75.4),
    (38.0, 100.3),
    (50.0, 118.8),
    (60.0, 143.1),
    (80.0, 172.0),
    (100.0, 208.7),
    (125.0, 254.5),
    (150.0, 298.6),
    (175.0, 376.7),
    (200.0, 376.7),
    (250.0, 456.2),
    (325.0, 559.9),
    (375.0, 678.9),
    (400.0, 870.9),
    (500.0, 870.9),
];

/// PEC 2017 Ch. 10 Table 10.1.1.5 (PDF pp. 961-962 (printed 936-937)): approximate area
/// (mm²) of TW/THW/THHW conductors.
// shortcut: the table lists no 175 or 375 mm², so those take the next larger listed
// size (200, 400).
pub const TW_CONDUCTOR_AREAS: [(f64, f64); 21] = [
    (2.0, 9.1),
    (3.5, 11.9),
    (5.5, 15.9),
    (8.0, 28.3),
    (14.0, 46.6),
    (22.0, 62.2),
    (30.0, 86.6),
    (38.0, 122.7),
    (50.0, 143.1),
    (60.0, 169.7),
    (80.0, 201.1),
    (100.0, 240.5),
    (125.0, 295.6),
    (150.0, 339.8),
    (175.0, 426.4),
    (200.0, 426.4),
    (250.0, 510.7),
    (325.0, 629.0),
    (375.0, 749.9),
    (400.0, 749.9),
    (500.0, 951.2),
];

/// PEC 2017 Table 4.30.14.2 (PDF p. 393 (printed 370)): full-load current of single-phase
/// AC motors, 230 V column (A), as `(horsepower, amperes)`. The table's currents apply to
/// 220–240 V systems.
pub const ONE_PHASE_MOTOR_FLC_230V: [(&str, f64); 12] = [
    ("1/6", 2.2),
    ("1/4", 2.9),
    ("1/3", 3.6),
    ("1/2", 4.9),
    ("3/4", 6.9),
    ("1", 8.0),
    ("1 1/2", 10.0),
    ("2", 12.0),
    ("3", 17.0),
    ("5", 28.0),
    ("7 1/2", 40.0),
    ("10", 50.0),
];

/// PEC 2017 Table 4.30.14.4 (PDF p. 395 (printed 372)): full-load current of three-phase
/// induction (squirrel cage and wound rotor) motors, 230 V column (A), for 220–240 V
/// systems; the PEC heads the column "230 Volts", and heda uses it for 230 V delta supplies.
/// 250–500 HP are marked "Based on UL 508".
pub const THREE_PHASE_MOTOR_FLC_230V: [(&str, f64); 27] = [
    ("1/2", 2.2),
    ("3/4", 3.2),
    ("1", 4.2),
    ("1 1/2", 6.0),
    ("2", 6.8),
    ("3", 9.6),
    ("5", 15.2),
    ("7 1/2", 22.0),
    ("10", 28.0),
    ("15", 42.0),
    ("20", 54.0),
    ("25", 68.0),
    ("30", 80.0),
    ("40", 104.0),
    ("50", 130.0),
    ("60", 154.0),
    ("75", 192.0),
    ("100", 248.0),
    ("125", 312.0),
    ("150", 360.0),
    ("200", 480.0),
    ("250", 604.0),
    ("300", 722.0),
    ("350", 828.0),
    ("400", 954.0),
    ("450", 1030.0),
    ("500", 1180.0),
];

/// PEC 2017 Table 4.30.14.4 (PDF p. 395 (printed 372)): full-load current of
/// synchronous-type, unity power factor motors, 230 V column (A); the table prints values
/// for 25-200 HP only and has no 400 V synchronous column. Footnote 1: ×1.1 at 90 % and
/// ×1.25 at 80 % power factor (`SYNCHRONOUS_POWER_FACTORS`).
pub const SYNCHRONOUS_MOTOR_FLC_230V: [(&str, f64); 10] = [
    ("25", 53.0),
    ("30", 63.0),
    ("40", 83.0),
    ("50", 104.0),
    ("60", 123.0),
    ("75", 155.0),
    ("100", 202.0),
    ("125", 253.0),
    ("150", 302.0),
    ("200", 400.0),
];

/// PEC 2017 Table 4.30.14.4 footnote 1 (PDF p. 395 (printed 372)): "For 90 and 80 percent
/// power factor, the figures shall be multiplied by 1.1 and 1.25, respectively", as
/// (power factor, multiplier), highest first.
pub const SYNCHRONOUS_POWER_FACTORS: [(f64, f64); 3] = [(1.0, 1.0), (0.9, 1.1), (0.8, 1.25)];

/// A synchronous motor's 230 V full-load current (`SYNCHRONOUS_MOTOR_FLC_230V`) at
/// `power_factor`, to 0.01 A: the multiplier of the highest listed power factor at or below
/// it; 80 %'s, the most current, when it is absent or lower. `None` for a horsepower the
/// column has no value for.
pub fn synchronous_flc_230(horsepower: &str, power_factor: Option<f64>) -> Option<f64> {
    let (_, unity) = SYNCHRONOUS_MOTOR_FLC_230V
        .iter()
        .find(|(hp, _)| *hp == horsepower)?;
    let factor = SYNCHRONOUS_POWER_FACTORS
        .iter()
        .find(|(pf, _)| power_factor.is_some_and(|p| p >= pf - 1e-9))
        .map_or(1.25, |(_, factor)| *factor);
    Some(crate::num::round(unity * factor, 2))
}

/// PEC 2017 Table 4.30.14.4, the column headed "400 Volts" (A). The table names no system;
/// heda uses it for 400Y/230 V wye supplies, a nominal voltage of 2.20.1.5(A) (heda's
/// inference).
/// The table prints no 400 V value for 450 HP, so it has no row here.
pub const THREE_PHASE_MOTOR_FLC_400V: [(&str, f64); 26] = [
    ("1/2", 1.3),
    ("3/4", 1.8),
    ("1", 2.3),
    ("1 1/2", 3.3),
    ("2", 4.3),
    ("3", 6.1),
    ("5", 9.7),
    ("7 1/2", 14.0),
    ("10", 18.0),
    ("15", 27.0),
    ("20", 34.0),
    ("25", 44.0),
    ("30", 51.0),
    ("40", 66.0),
    ("50", 83.0),
    ("60", 103.0),
    ("75", 128.0),
    ("100", 165.0),
    ("125", 208.0),
    ("150", 240.0),
    ("200", 320.0),
    ("250", 403.0),
    ("300", 482.0),
    ("350", 560.0),
    ("400", 636.0),
    ("500", 786.0),
];

/// PEC 2017 Table 4.30.14.5(A) (PDF p. 395 (printed 372)): maximum locked-rotor
/// current of single-phase motors, 230 V column (A), as `(horsepower, amperes)`. The table
/// starts at 1/2 HP.
pub const ONE_PHASE_MOTOR_LRC_230V: [(&str, f64); 9] = [
    ("1/2", 29.4),
    ("3/4", 41.4),
    ("1", 48.0),
    ("1 1/2", 60.0),
    ("2", 72.0),
    ("3", 102.0),
    ("5", 168.0),
    ("7 1/2", 240.0),
    ("10", 300.0),
];

/// PEC 2017 Table 4.30.14.5(B) (PDF p. 396 (printed 373)): maximum locked-rotor
/// current of polyphase Design B, C and D motors, as `(horsepower, 230 V, 400 V)` amperes;
/// the table prints no 400 V value from 250 HP. "Design A motors are not limited to a
/// maximum starting current or locked rotor current."
pub const THREE_PHASE_MOTOR_LRC: [(&str, f64, Option<f64>); 27] = [
    ("1/2", 20.0, Some(20.0)),
    ("3/4", 25.0, Some(20.0)),
    ("1", 30.0, Some(20.0)),
    ("1 1/2", 40.0, Some(27.0)),
    ("2", 50.0, Some(34.0)),
    ("3", 64.0, Some(43.0)),
    ("5", 92.0, Some(61.0)),
    ("7 1/2", 127.0, Some(84.0)),
    ("10", 162.0, Some(107.0)),
    ("15", 232.0, Some(154.0)),
    ("20", 290.0, Some(194.0)),
    ("25", 365.0, Some(243.0)),
    ("30", 435.0, Some(289.0)),
    ("40", 580.0, Some(387.0)),
    ("50", 725.0, Some(482.0)),
    ("60", 870.0, Some(578.0)),
    ("75", 1085.0, Some(722.0)),
    ("100", 1450.0, Some(965.0)),
    ("125", 1815.0, Some(1207.0)),
    ("150", 2170.0, Some(1441.0)),
    ("200", 2900.0, Some(1927.0)),
    ("250", 3650.0, None),
    ("300", 4400.0, None),
    ("350", 5100.0, None),
    ("400", 5800.0, None),
    ("450", 6500.0, None),
    ("500", 7250.0, None),
];

/// Looks a value up in a `(key, value)` table by exact key (`8.0` finds the `8.0` entry).
pub fn lookup<T>(table: &[(f64, T)], key: f64) -> Option<&T> {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, value)| value)
}

/// PEC 2017 Table 6.90.2.1(A) (PDF p. 695 (printed 671)): voltage correction factors for
/// crystalline and multicrystalline silicon modules, for ambients below 25 °C, as `(lowest
/// °C of the row's range, factor)`, warmest first: the row "24 to 20" is `(20.0, 1.02)`.
pub const PV_VOLTAGE_CORRECTION: [(f64, f64); 13] = [
    (20.0, 1.02),
    (15.0, 1.04),
    (10.0, 1.06),
    (5.0, 1.08),
    (0.0, 1.10),
    (-5.0, 1.12),
    (-10.0, 1.14),
    (-15.0, 1.16),
    (-20.0, 1.18),
    (-25.0, 1.20),
    (-30.0, 1.21),
    (-35.0, 1.23),
    (-40.0, 1.25),
];

/// PEC 2017 Table 2.20.3.15 (PDF p. 80 (printed 57)): demand factors for household
/// electric clothes dryers, by the number of dryers.
pub fn dryer_demand_factor(dryers: f64) -> f64 {
    let percent = match dryers {
        n if n <= 4.0 => 100.0,
        n if n <= 5.0 => 85.0,
        n if n <= 6.0 => 75.0,
        n if n <= 7.0 => 65.0,
        n if n <= 8.0 => 60.0,
        n if n <= 9.0 => 55.0,
        n if n <= 10.0 => 50.0,
        n if n <= 11.0 => 47.0,
        n if n <= 23.0 => 47.0 - (n - 11.0),
        n if n <= 42.0 => 35.0 - 0.5 * (n - 23.0),
        // As printed, though 42 dryers take 25.5 %: the PEC's 75 % is above every row from
        // 7 on (NEC 220.54 reads 25 %); heda keeps the printed, larger value.
        _ => 75.0,
    };
    percent / 100.0
}

/// PEC 2017 Table 2.20.3.5 (PDF p. 79 (printed 56)): non-dwelling receptacle loads, the
/// first 10 kVA or less at 100 %, the remainder over 10 kVA at 50 %.
pub fn receptacle_demand(va: f64) -> f64 {
    va.min(10_000.0) + (va - 10_000.0).max(0.0) * 0.5
}

/// PEC 2017 Table 2.20.3.16 (PDF p. 81 (printed 58)), by the number of appliances:
/// `(up_to, column_a_percent, column_b_percent, column_c_kw)`. Column A is for ratings
/// less than 3½ kW, B for 3½ kW through 8¾ kW, C the maximum demand for ratings not over
/// 12 kW. Past 25, Column C is 15 kW + 1 kW for each range to 40 and 25 kW + ¾ kW for each
/// range above (`cooking_column_c_kw`).
const COOKING_DEMAND: [(f64, f64, f64, f64); 30] = [
    (1.0, 80.0, 80.0, 8.0),
    (2.0, 75.0, 65.0, 11.0),
    (3.0, 70.0, 55.0, 14.0),
    (4.0, 66.0, 50.0, 17.0),
    (5.0, 62.0, 45.0, 20.0),
    (6.0, 59.0, 43.0, 21.0),
    (7.0, 56.0, 40.0, 22.0),
    (8.0, 53.0, 36.0, 23.0),
    (9.0, 51.0, 35.0, 24.0),
    (10.0, 49.0, 34.0, 25.0),
    (11.0, 47.0, 32.0, 26.0),
    (12.0, 45.0, 32.0, 27.0),
    (13.0, 43.0, 32.0, 28.0),
    (14.0, 41.0, 32.0, 29.0),
    (15.0, 40.0, 32.0, 30.0),
    (16.0, 39.0, 28.0, 31.0),
    (17.0, 38.0, 28.0, 32.0),
    (18.0, 37.0, 28.0, 33.0),
    (19.0, 36.0, 28.0, 34.0),
    (20.0, 35.0, 28.0, 35.0),
    (21.0, 34.0, 26.0, 36.0),
    (22.0, 33.0, 26.0, 37.0),
    (23.0, 32.0, 26.0, 38.0),
    (24.0, 31.0, 26.0, 39.0),
    (25.0, 30.0, 26.0, 40.0),
    (30.0, 30.0, 24.0, f64::NAN),
    (40.0, 30.0, 22.0, f64::NAN),
    (50.0, 30.0, 20.0, f64::NAN),
    (60.0, 30.0, 18.0, f64::NAN),
    (f64::INFINITY, 30.0, 16.0, f64::NAN),
];

/// The Table 2.20.3.16 row of `appliances` appliances.
fn cooking_row(appliances: f64) -> (f64, f64, f64, f64) {
    COOKING_DEMAND
        .into_iter()
        .find(|(up_to, ..)| appliances <= *up_to)
        .unwrap_or((f64::INFINITY, 30.0, 16.0, f64::NAN))
}

/// Table 2.20.3.16 Column C, kW, for `appliances` appliances.
pub fn cooking_column_c_kw(appliances: f64) -> f64 {
    match cooking_row(appliances).3 {
        kw if kw.is_finite() => kw,
        _ if appliances <= 40.0 => 15.0 + appliances,
        _ => 25.0 + 0.75 * appliances,
    }
}

/// The household cooking appliances of a feeder (2.20.3.16), as Table 2.20.3.16 reads
/// them: how many, their ratings with 12 kW for any under 12 kW (Note 2's average), and
/// those of Column A (over 1¾ kW, less than 3½ kW) and Column B (3½ kW through 8¾ kW),
/// count and VA, for Note 3. Only appliances over 1¾ kW up to 27 kW are tallied (the
/// table's title; Notes 1, 2).
// shortcut: 2.20.3.16's "twice the maximum number connected between any two phases" for
// single-phase ranges on a 3-phase 4-wire feeder is not applied (heda counts them all);
// Note 4 (branch-circuit load) is not applied, a range's branch circuit carries its
// nameplate; Note 5 (instructional programs) only widens where the table applies.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CookingTally {
    pub units: f64,
    pub floored_va: f64,
    pub a_units: f64,
    pub a_va: f64,
    pub b_units: f64,
    pub b_va: f64,
}

impl std::ops::Add for CookingTally {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        CookingTally {
            units: self.units + other.units,
            floored_va: self.floored_va + other.floored_va,
            a_units: self.a_units + other.a_units,
            a_va: self.a_va + other.a_va,
            b_units: self.b_units + other.b_units,
            b_va: self.b_va + other.b_va,
        }
    }
}

impl CookingTally {
    /// `units` appliances of `rating` VA each.
    pub fn of(units: f64, rating: f64) -> Self {
        if !(units > 0.0 && rating > 1750.0 && rating <= 27_000.0) {
            return Self::default();
        }
        let va = units * rating;
        let (a, b) = if rating < 3500.0 {
            ((units, va), (0.0, 0.0))
        } else if rating <= 8750.0 {
            ((0.0, 0.0), (units, va))
        } else {
            ((0.0, 0.0), (0.0, 0.0))
        };
        CookingTally {
            units,
            floored_va: units * rating.max(12_000.0),
            a_units: a.0,
            a_va: a.1,
            b_units: b.0,
            b_va: b.1,
        }
    }

    /// The demand VA: Column C ("to be used in all cases except as otherwise permitted in
    /// Note 3"), raised 5 % for each kilowatt or major fraction thereof by which the
    /// average rating (12 kW for any under 12 kW) exceeds 12 kW (Notes 1, 2); or, where
    /// every appliance is over 1¾ kW through 8¾ kW, Note 3's sum of Column A and Column B
    /// on their own counts, when that is less.
    pub fn demand(self) -> f64 {
        if self.units <= 0.0 {
            return 0.0;
        }
        let excess = crate::num::snap(self.floored_va / self.units / 1000.0 - 12.0).max(0.0);
        let kilowatts = excess.floor() + if excess.fract() > 0.5 { 1.0 } else { 0.0 };
        let column_c = cooking_column_c_kw(self.units) * 1000.0 * (1.0 + 0.05 * kilowatts);
        if self.a_units + self.b_units < self.units {
            return column_c;
        }
        let note_3 = self.a_va * cooking_row(self.a_units).1 / 100.0
            + self.b_va * cooking_row(self.b_units).2 / 100.0;
        column_c.min(note_3)
    }
}
