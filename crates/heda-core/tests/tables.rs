//! Every cell of the PEC 2017 tables heda keeps in `tables.rs`, asserted against the
//! values read off the rendered pages of the PEC 2017 Part 1 PDF (the text layer is
//! corrupt in places). The expected values are typed here from the PEC, not from the
//! engine, so a mistyped cell in `tables.rs` fails one of these.

use heda_core::arc_flash::ppe;
use heda_core::sizing::{adjustment_factor, egc_size, Egc};
use heda_core::tables::*;

/// PEC 2017 Table 2.40.1.6(A), PDF p. 109 (printed 86): standard ampere ratings for fuses
/// and inverse time circuit breakers, all 37, in the PEC's order.
#[test]
fn standard_ampere_ratings_table_2_40_1_6_a() {
    let pec = [
        15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0,
        125.0, 150.0, 175.0, 200.0, 225.0, 250.0, 300.0, 350.0, 400.0, 450.0, 500.0, 600.0, 700.0,
        800.0, 1000.0, 1200.0, 1600.0, 2000.0, 2500.0, 3000.0, 4000.0, 5000.0, 6000.0,
    ];
    assert_eq!(STANDARD_AMPERE_RATINGS, pec);
}

/// PEC 2017 Table 3.10.2.6(B)(16), copper, PDF p. 197 (printed 174): allowable ampacity
/// at 30 °C, 60 °C / 75 °C / 90 °C columns, every row.
#[test]
fn copper_ampacities_table_3_10_2_6_b_16() {
    let pec = [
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
    assert_eq!(COPPER_AMPACITIES, pec);
}

/// PEC 2017 Table 3.10.2.6(B)(2)(a), PDF p. 193 (printed 170): ambient correction factors
/// based on 30 °C, every row; a dash (the conductor may not be used) is `None`.
#[test]
fn ambient_correction_factors_table_3_10_2_6_b_2_a() {
    let pec = [
        (10.0, [Some(1.29), Some(1.20), Some(1.15)]),
        (15.0, [Some(1.22), Some(1.15), Some(1.12)]),
        (20.0, [Some(1.15), Some(1.11), Some(1.08)]),
        (25.0, [Some(1.08), Some(1.05), Some(1.04)]),
        (30.0, [Some(1.00), Some(1.00), Some(1.00)]),
        (35.0, [Some(0.91), Some(0.94), Some(0.96)]),
        (40.0, [Some(0.82), Some(0.88), Some(0.91)]),
        (45.0, [Some(0.71), Some(0.82), Some(0.87)]),
        (50.0, [Some(0.58), Some(0.75), Some(0.82)]),
        (55.0, [Some(0.41), Some(0.67), Some(0.76)]),
        (60.0, [None, Some(0.58), Some(0.71)]),
        (65.0, [None, Some(0.47), Some(0.65)]),
        (70.0, [None, Some(0.33), Some(0.58)]),
        (75.0, [None, None, Some(0.50)]),
        (80.0, [None, None, Some(0.41)]),
        (85.0, [None, None, Some(0.29)]),
    ];
    assert_eq!(AMBIENT_CORRECTION_FACTORS, pec);
}

/// PEC 2017 Table 3.10.2.6(B)(3)(a), PDF p. 195 (printed 172): adjustment factors for more
/// than three current-carrying conductors, all bands at both ends: 4–6 80 %, 7–9 70 %,
/// 10–20 50 %, 21–30 45 %, 31–40 40 %, 41 and above 35 % (1–3 is no adjustment).
#[test]
fn adjustment_factor_bands_table_3_10_2_6_b_3_a() {
    for (conductors, pec) in [
        (1.0, 1.0),
        (3.0, 1.0),
        (4.0, 0.80),
        (6.0, 0.80),
        (7.0, 0.70),
        (9.0, 0.70),
        (10.0, 0.50),
        (20.0, 0.50),
        (21.0, 0.45),
        (30.0, 0.45),
        (31.0, 0.40),
        (40.0, 0.40),
        (41.0, 0.35),
        (60.0, 0.35),
    ] {
        assert_eq!(
            adjustment_factor(conductors),
            pec,
            "{conductors} conductors"
        );
    }
}

/// PEC 2017 Table 4.30.14.5(A), PDF p. 395 (printed 372): maximum locked-rotor current of
/// single-phase motors, 230 V column, every row (the table starts at 1/2 HP).
#[test]
fn one_phase_motor_lrc_table_4_30_14_5_a() {
    let pec = [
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
    assert_eq!(ONE_PHASE_MOTOR_LRC_230V, pec);
}

/// PEC 2017 Table 4.30.14.5(B), PDF p. 396 (printed 373): maximum locked-rotor current of
/// polyphase Design B, C and D motors, 230 V and 400 V columns, every row; the 400 V column
/// prints a dash from 250 HP.
#[test]
fn three_phase_motor_lrc_table_4_30_14_5_b() {
    let pec = [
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
    assert_eq!(THREE_PHASE_MOTOR_LRC, pec);
}

/// PEC 2017 2.40.1.4(D)(3), (5), (7), PDF p. 107 (printed 84): 2.0 mm² copper 15 A,
/// 3.5 mm² 20 A, 5.5 mm² 30 A.
#[test]
fn small_conductor_protection_2_40_1_4_d() {
    assert_eq!(
        SMALL_CONDUCTOR_PROTECTION,
        [(2.0, 15.0), (3.5, 20.0), (5.5, 30.0)]
    );
}

/// PEC 2017 Table 2.50.6.13, PDF p. 147 (printed 124): copper EGC by the rating of the
/// overcurrent device ahead of it, "not exceeding" each row. Every row is asserted at its
/// limit and just above the row before; past 6000 A the table ends.
#[test]
fn egc_table_2_50_6_13() {
    let pec = [
        (15.0, 2.0),
        (20.0, 3.5),
        (30.0, 5.5),
        (40.0, 5.5),
        (60.0, 5.5),
        (100.0, 8.0),
        (200.0, 14.0),
        (300.0, 22.0),
        (400.0, 30.0),
        (500.0, 30.0),
        (600.0, 38.0),
        (800.0, 50.0),
        (1000.0, 60.0),
        (1200.0, 80.0),
        (1600.0, 100.0),
        (2000.0, 125.0),
        (2500.0, 175.0),
        (3000.0, 200.0),
        (4000.0, 250.0),
        (5000.0, 375.0),
        (6000.0, 400.0),
    ];
    let mut below = 0.0;
    for (limit, size) in pec {
        assert_eq!(egc_size(limit), Egc::Size(size), "{limit} A");
        assert_eq!(egc_size(below + 0.5), Egc::Size(size), "over {below} A");
        below = limit;
    }
    assert_eq!(egc_size(6000.5), Egc::Error);
}

/// PEC 2017 Table 2.50.3.17, PDF p. 136 (printed 113): copper GEC by the largest copper
/// service-entrance conductor, up to each row's area; over 500 mm², 80 mm².
#[test]
fn gec_table_2_50_3_17() {
    let pec = [
        (30.0, 8.0),
        (50.0, 14.0),
        (80.0, 22.0),
        (175.0, 30.0),
        (325.0, 50.0),
        (500.0, 60.0),
    ];
    assert_eq!(GEC_COPPER, pec);
    assert_eq!(GEC_COPPER_OVER_500, 80.0);
}

/// PEC 2017 Table 2.50.5.13(C)(1), PDF p. 140 (printed 117): copper bonding jumper by the
/// largest copper ungrounded conductor, up to each row's area (over 500 mm² is Note 1's
/// 12½ %, tested in grounding.rs).
#[test]
fn bonding_jumper_table_2_50_5_13_c_1() {
    let pec = [
        (30.0, 8.0),
        (50.0, 14.0),
        (80.0, 22.0),
        (175.0, 30.0),
        (325.0, 50.0),
        (500.0, 60.0),
    ];
    assert_eq!(BONDING_JUMPER_COPPER, pec);
}

/// PEC 2017 Ch. 10 Table 10.1.1.4, Rigid PVC Conduit Schedule 80, PDF p. 959 (printed
/// 934): trade size (mm) and the 1 wire, 2 wires and over 2 wires areas (mm²). The 2 wires
/// header misprints 53 %; its areas are 31 % of the total.
#[test]
fn pvc_schedule_80_areas_table_10_1_1_4() {
    let pec = [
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
    assert_eq!(CONDUIT_FILL_AREAS, pec);
}

/// The area heda keeps for `size` in an area table.
fn area(table: &[(f64, f64)], size: f64) -> f64 {
    table
        .iter()
        .find(|(s, _)| *s == size)
        .map_or(f64::NAN, |(_, a)| *a)
}

/// PEC 2017 Ch. 10 Table 10.1.1.5, PDF pp. 962-963 (printed 937-938): approximate area of
/// THHN/THWN/THWN-2, every listed size. 175 and 400 mm² are not listed; heda takes the next
/// larger listed size for them (200 and 500).
#[test]
fn thhn_areas_table_10_1_1_5() {
    let pec = [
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
        (200.0, 376.7),
        (250.0, 456.2),
        (325.0, 559.9),
        (375.0, 678.9),
        (500.0, 870.9),
    ];
    for (size, pec_area) in pec {
        assert_eq!(area(&THHN_CONDUCTOR_AREAS, size), pec_area, "{size} mm²");
    }
    assert_eq!(area(&THHN_CONDUCTOR_AREAS, 175.0), 376.7);
    assert_eq!(area(&THHN_CONDUCTOR_AREAS, 400.0), 870.9);
    assert_eq!(THHN_CONDUCTOR_AREAS.len(), pec.len() + 2);
}

/// PEC 2017 Ch. 10 Table 10.1.1.5, PDF pp. 961-962 (printed 936-937): approximate area of
/// TW/THW/THHW, every listed size to 500 mm². 175 and 375 mm² are not listed; heda takes the
/// next larger listed size for them (200 and 400).
#[test]
fn tw_areas_table_10_1_1_5() {
    let pec = [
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
        (200.0, 426.4),
        (250.0, 510.7),
        (325.0, 629.0),
        (400.0, 749.9),
        (500.0, 951.2),
    ];
    for (size, pec_area) in pec {
        assert_eq!(area(&TW_CONDUCTOR_AREAS, size), pec_area, "{size} mm²");
    }
    assert_eq!(area(&TW_CONDUCTOR_AREAS, 175.0), 426.4);
    assert_eq!(area(&TW_CONDUCTOR_AREAS, 375.0), 749.9);
    assert_eq!(TW_CONDUCTOR_AREAS.len(), pec.len() + 2);
}

/// PEC 2017 Table 4.30.14.2, PDF p. 393 (printed 370): full-load current of single-phase
/// AC motors, 230 V column, every row.
#[test]
fn one_phase_motor_flc_table_4_30_14_2() {
    let pec = [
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
    assert_eq!(ONE_PHASE_MOTOR_FLC_230V, pec);
}

/// PEC 2017 Table 4.30.14.4, PDF p. 395 (printed 372): full-load current of three-phase
/// induction motors, 230 V and 400 V columns, every row (400 V prints a dash at 450 HP,
/// which heda leaves out), and the synchronous-type unity power factor 230 V column, which
/// prints values for 25-200 HP only.
#[test]
fn three_phase_motor_flc_table_4_30_14_4() {
    let pec: [(&str, f64, Option<f64>); 27] = [
        ("1/2", 2.2, Some(1.3)),
        ("3/4", 3.2, Some(1.8)),
        ("1", 4.2, Some(2.3)),
        ("1 1/2", 6.0, Some(3.3)),
        ("2", 6.8, Some(4.3)),
        ("3", 9.6, Some(6.1)),
        ("5", 15.2, Some(9.7)),
        ("7 1/2", 22.0, Some(14.0)),
        ("10", 28.0, Some(18.0)),
        ("15", 42.0, Some(27.0)),
        ("20", 54.0, Some(34.0)),
        ("25", 68.0, Some(44.0)),
        ("30", 80.0, Some(51.0)),
        ("40", 104.0, Some(66.0)),
        ("50", 130.0, Some(83.0)),
        ("60", 154.0, Some(103.0)),
        ("75", 192.0, Some(128.0)),
        ("100", 248.0, Some(165.0)),
        ("125", 312.0, Some(208.0)),
        ("150", 360.0, Some(240.0)),
        ("200", 480.0, Some(320.0)),
        ("250", 604.0, Some(403.0)),
        ("300", 722.0, Some(482.0)),
        ("350", 828.0, Some(560.0)),
        ("400", 954.0, Some(636.0)),
        ("450", 1030.0, None),
        ("500", 1180.0, Some(786.0)),
    ];
    let v230: Vec<(&str, f64)> = pec.iter().map(|&(hp, a, _)| (hp, a)).collect();
    let v400: Vec<(&str, f64)> = pec
        .iter()
        .filter_map(|&(hp, _, a)| a.map(|a| (hp, a)))
        .collect();
    assert_eq!(THREE_PHASE_MOTOR_FLC_230V.to_vec(), v230);
    assert_eq!(THREE_PHASE_MOTOR_FLC_400V.to_vec(), v400);
    let synchronous = [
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
    assert_eq!(SYNCHRONOUS_MOTOR_FLC_230V, synchronous);
}

/// PEC 2017 Appendix H, "Arc-Flash Hazard Risk Categories and PPE Ratings", PDF p. 1107
/// (printed 1081): the minimum PPE rating and clothing of every category; category 0 has
/// no rating (N/A), past 100 cal/cm² the table has no row.
#[test]
fn ppe_text_of_every_appendix_h_category() {
    for (category, pec) in [
        (Some(0), "4.5 - 14.0 oz/yd² untreated cotton"),
        (Some(1), "4 cal/cm²: Flame retardant (FR) shirt and pants"),
        (
            Some(2),
            "8 cal/cm²: Cotton underclothing plus FR shirt and pants",
        ),
        (
            Some(3),
            "25 cal/cm²: Cotton underclothing plus FR shirt, pants, overalls or equivalent",
        ),
        (
            Some(4),
            "40 cal/cm²: Cotton underclothing plus FR shirt, pants, plus double layer switching coat and pants or equivalent",
        ),
        (
            Some(5),
            "100 cal/cm²: Cotton underclothing plus FR shirt, pants, plus multi-layer switching suit or equivalent",
        ),
        (None, "Above 100 cal/cm², no PPE in Appendix H"),
    ] {
        assert_eq!(ppe(category), pec, "category {category:?}");
    }
}
