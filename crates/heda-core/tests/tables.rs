//! Every cell of the PEC 2017 tables heda keeps in `tables.rs`, asserted against the
//! values read off the rendered pages of the PEC 2017 Part 1 PDF (the text layer is
//! corrupt in places). The expected values are typed here from the PEC, not from the
//! engine, so a mistyped cell in `tables.rs` fails one of these.

use heda_core::arc_flash::ppe;
use heda_core::sizing::adjustment_factor;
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
