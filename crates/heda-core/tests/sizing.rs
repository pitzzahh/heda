//! Hand-worked sizing cases, ported from `src/lib/utils/computations/sizing.test.ts`.

use heda_core::model::load_types::*;
use heda_core::model::motor_types::*;
use heda_core::sizing::*;

/// A conductor sized on the breaker rating (no 2.40.1.4(B) next size up, as on a
/// multioutlet circuit), so `at` is the ampacity asked for; heda's default conductor is
/// THHN, 90 °C, at 30 °C ambient.
fn panel(at: f64) -> ConductorInput<'static> {
    ConductorInput {
        sets: 1.0,
        qty: 2.0,
        ambient_temp: 30.0,
        sizing: Sizing::Main,
        at,
        current: 0.0,
        rating: Rating::C90,
        design_letter: false,
        next_up: false,
        nonlinear_neutral: false,
    }
}

/// The same circuit on another insulation and ambient.
fn at_ambient(at: f64, rating: Rating, ambient_temp: f64) -> ConductorInput<'static> {
    ConductorInput {
        rating,
        ambient_temp,
        ..panel(at)
    }
}

mod breaker_rating_pec_2017_table_2_40_1_6_a_and_2_10_2_3_a {
    use super::*;

    #[test]
    fn a_continuous_load_takes_125_percent() {
        // 2.10.2.3(A): 20 A × 1.25 = 25 A; 17 A × 1.25 = 21.25 A. On one outlet (an
        // individual branch circuit) any Table 2.40.1.6(A) rating: 25 A, not 30 A.
        assert_eq!(
            ampere_trip(20.0, Some(LIGHTING_LOAD), true, false, 1.0),
            25.0
        );
        assert_eq!(
            ampere_trip(17.0, Some(CONVENIENCE_OUTLET), true, false, 1.0),
            25.0
        );
    }

    /// PEC 2017 2.10.2.1: "The rating for other than individual branch circuits shall be
    /// 15, 20, 30, 40, and 50 amperes."
    #[test]
    fn two_or_more_outlets_take_the_2_10_2_1_ratings() {
        // 21.25 A and 25 A both go up to 30 A; 25 A is no multioutlet rating.
        assert_eq!(
            ampere_trip(20.0, Some(LIGHTING_LOAD), true, false, 8.0),
            30.0
        );
        assert_eq!(
            ampere_trip(17.0, Some(CONVENIENCE_OUTLET), true, false, 25.0),
            30.0
        );
        // 32 A × 1.25 = 40 A; 33 A × 1.25 = 41.25 A → 50 A, not 45 A.
        assert_eq!(
            ampere_trip(32.0, Some(LIGHTING_LOAD), true, false, 2.0),
            40.0
        );
        assert_eq!(
            ampere_trip(33.0, Some(LIGHTING_LOAD), true, false, 2.0),
            50.0
        );
    }

    /// 2.10.2.6(D): over 50 A only nonlighting outlet loads, and 2.10.2.1 ends the
    /// multioutlet ratings at 50 A: 41 A × 1.25 = 51.25 A has none (0, as past the table).
    #[test]
    fn no_multioutlet_circuit_is_over_50_a() {
        assert_eq!(
            ampere_trip(41.0, Some(LIGHTING_LOAD), true, false, 2.0),
            0.0
        );
        assert_eq!(
            ampere_trip(41.0, Some(CONVENIENCE_OUTLET), true, false, 2.0),
            0.0
        );
    }

    /// 2.10.1.11(B): a load calculated in VA/m² is evenly proportioned among multioutlet
    /// branch circuits, so a general lighting row takes their ratings whatever its area.
    #[test]
    fn a_general_lighting_load_is_on_multioutlet_circuits() {
        // 500 m² office at 28 VA/m²: 14 000 VA ÷ 230 V = 60.87 A, × 1.25 = 76.09 A: not one
        // 80 A circuit.
        let current = 14_000.0 / 230.0;
        assert_eq!(
            ampere_trip(current, Some(GENERAL_LIGHTING), true, false, 500.0),
            0.0
        );
        // 6 240 VA: 27.13 A × 1.25 = 33.91 A → 40 A, not 35 A.
        assert_eq!(
            ampere_trip(6_240.0 / 230.0, Some(GENERAL_LIGHTING), true, false, 260.0),
            40.0
        );
    }

    /// 4.24.1.3(A): branch circuits supplying two or more outlets for fixed electric
    /// space-heating equipment are rated not over 30 A.
    #[test]
    fn heating_on_two_or_more_outlets_is_30_a_at_most() {
        // 24 A × 1.25 = 30 A fits; 25 A × 1.25 = 31.25 A does not (0). One heater may.
        assert_eq!(
            ampere_trip(24.0, Some(HEATING_EQUIPMENT), true, false, 2.0),
            30.0
        );
        assert_eq!(
            ampere_trip(25.0, Some(HEATING_EQUIPMENT), true, false, 2.0),
            0.0
        );
        assert_eq!(
            ampere_trip(25.0, Some(HEATING_EQUIPMENT), true, false, 1.0),
            35.0
        );
    }

    /// What the row says when the load needs more circuits, or a 30–50 A lighting circuit.
    #[test]
    fn the_row_says_how_many_20_a_circuits_a_lighting_load_needs() {
        // 76.09 A ÷ 20 A → 4 circuits (2.10.1.11(B)).
        let office =
            multioutlet_warning(Some(GENERAL_LIGHTING), 500.0, 14_000.0 / 230.0, true, 0.0);
        assert!(
            office.is_some_and(|w| w.contains("4 circuits of 20 A") && w.contains("2.10.1.11(B)"))
        );
        // 40 A lighting: heavy-duty lampholders, not in a dwelling unit (2.10.2.6(B), (C)); 2 × 20 A.
        let dock = multioutlet_warning(Some(GENERAL_LIGHTING), 260.0, 6_240.0 / 230.0, true, 40.0);
        assert!(dock.is_some_and(
            |w| w.contains("heavy-duty lampholders") && w.contains("2 circuits of 20 A")
        ));
        // 20 A and below, or a single outlet: nothing to say.
        assert_eq!(
            multioutlet_warning(Some(LIGHTING_LOAD), 8.0, 16.0, true, 20.0),
            None
        );
        assert_eq!(
            multioutlet_warning(Some(LIGHTING_LOAD), 1.0, 20.0, true, 25.0),
            None
        );
        // Heating past 30 A: 25 A × 1.25 = 31.25 A → 2 circuits of 30 A (4.24.1.3(A)).
        let heat = multioutlet_warning(Some(HEATING_EQUIPMENT), 2.0, 25.0, true, 0.0);
        assert!(heat.is_some_and(|w| w.contains("2 circuits of 30 A") && w.contains("4.24.1.3(A)")));
    }

    #[test]
    fn a_noncontinuous_load_takes_100_percent() {
        // 2.10.2.3(A) adds 25 % to the continuous load only: 17 A → 20 A, 20 A → 20 A.
        assert_eq!(
            ampere_trip(17.0, Some(CONVENIENCE_OUTLET), false, false, 1.0),
            20.0
        );
        assert_eq!(
            ampere_trip(20.0, Some(LIGHTING_LOAD), false, false, 1.0),
            20.0
        );
    }

    #[test]
    fn three_hp_1p_motor_flc_17_a_times_2_5_is_42_5_a_next_45_a() {
        // Table 4.30.14.2: 3 hp at 230 V is 17 A; Table 4.30.4.2: inverse time breaker 250 %,
        // whether or not the load is marked continuous.
        assert_eq!(
            ampere_trip(17.0, Some(ONE_P_MOTOR_HORSE_POWER), true, false, 1.0),
            45.0
        );
        assert_eq!(
            ampere_trip(17.0, Some(ONE_P_MOTOR_HORSE_POWER), false, false, 1.0),
            45.0
        );
    }

    #[test]
    fn heating_is_continuous_per_4_24_1_3_b() {
        assert_eq!(
            ampere_trip(20.0, Some(HEATING_EQUIPMENT), false, false, 1.0),
            25.0
        );
    }

    #[test]
    fn a_small_load_takes_the_smallest_rating_15_a() {
        // Table 2.40.1.6(A) starts at 15 A, which also protects 2.0 mm² (2.40.1.4(D)(3)).
        assert_eq!(
            ampere_trip(5.0, Some(CONVENIENCE_OUTLET), true, false, 1.0),
            15.0
        );
        assert_eq!(
            ampere_trip(5.0, Some(LIGHTING_LOAD), true, false, 1.0),
            15.0
        );
        assert_eq!(
            ampere_trip(0.0, Some(CONVENIENCE_OUTLET), false, false, 1.0),
            15.0
        );
    }

    #[test]
    fn dwelling_circuits_of_2_10_1_11_c_are_20_a() {
        // A 1500 VA small-appliance circuit (2.20.3.13) is 6.52 A × 1.25 = 8.15 A, yet
        // 2.10.1.11(C)(1)–(4) make it, and the laundry, bathroom and garage ones, 20 A.
        assert_eq!(
            ampere_trip(1500.0 / 230.0, Some(CONVENIENCE_OUTLET), true, true, 1.0),
            20.0
        );
        assert_eq!(
            ampere_trip(0.0, Some(CONVENIENCE_OUTLET), false, true, 1.0),
            20.0
        );
    }

    #[test]
    fn a_dwelling_circuit_past_20_a_has_no_rating() {
        // 2.10.1.11(C) fixes these circuits at 20 A: 4000 VA continuous is 17.39 A × 1.25 =
        // 21.7 A, which no 20 A circuit carries, so the load must be split, not given 25 A.
        assert_eq!(
            ampere_trip(4000.0 / 230.0, Some(CONVENIENCE_OUTLET), true, true, 1.0),
            0.0
        );
        // Exactly 20 A still fits: 16 A × 1.25.
        assert_eq!(
            ampere_trip(16.0, Some(CONVENIENCE_OUTLET), true, true, 1.0),
            20.0
        );
        // Without a breaker nothing protects a conductor, so none is sized (2.40.1.4: 2.0
        // mm² is a 15 A conductor, (D)), nor its EGC or conduit, and the row says to split.
        let row = |load_data: serde_json::Value| {
            let tree = vec![
                serde_json::json!({ "id": "root", "node_type": "root",
                    "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
                serde_json::json!({ "id": "L", "node_type": "load", "parent_id": "root",
                    "circuit_number": 1, "conductor_sets": 1, "conductor_qty": 2,
                    "load_data": load_data }),
            ];
            let mut session = heda_core::session::Session::default();
            session.open(serde_json::json!({}), tree).unwrap().rows["L"].clone()
        };
        let dwelling = row(
            serde_json::json!({ "load_type": CONVENIENCE_OUTLET, "quantity": 1,
            "varies": 4000, "continuous": true, "dwelling_circuit": "small_appliance" }),
        );
        assert_eq!(dwelling.at, 0.0);
        assert_eq!(dwelling.conductor_size, -1.0);
        assert_eq!(dwelling.egc_size, Egc::Size(-1.0));
        assert_eq!(dwelling.conduit_size, Conduit::Size(-1.0));
        assert!(dwelling
            .breaker_warning
            .is_some_and(|w| w.contains("2.10.1.11(C) circuits are 20 A: split this load")));
        // A multioutlet circuit past 2.10.2.1's 50 A: 13000 VA ÷ 230 V = 56.5 A.
        let multioutlet = row(
            serde_json::json!({ "load_type": LIGHTING_LOAD, "quantity": 2,
            "varies": 6500, "continuous": false }),
        );
        assert_eq!((multioutlet.at, multioutlet.conductor_size), (0.0, -1.0));
    }

    #[test]
    fn a_feeder_without_motors_takes_the_next_rating_up() {
        // 2.15.1.3: 72 A continuous × 1.25 = 90 A; 437.5 A → 450 A; 5 A → 15 A.
        assert_eq!(feeder_trip(90.0, 90.0, false), 90.0);
        assert_eq!(feeder_trip(437.5, 437.5, false), 450.0);
        assert_eq!(feeder_trip(5.0, 5.0, false), 15.0);
    }

    #[test]
    fn a_motor_feeder_takes_the_largest_rating_within_its_4_30_5_2_ceiling() {
        // App. D Ex. D10: 83.5 A load, 131 A ceiling → 125 A.
        assert_eq!(feeder_trip(83.5, 131.0, true), 125.0);
        // No rating between 81 and 84 A: 4.30.5.2(A) "not greater than" the ceiling, and
        // it has no next-higher exception, so 80 A, never 90 A.
        assert_eq!(feeder_trip(81.0, 84.0, true), 80.0);
        // A ceiling under the smallest standard rating has none (0, "no valid AT").
        assert_eq!(feeder_trip(9.0, 12.0, true), 0.0);
        // Motors with other loads (4.30.5.3) keep the next rating up from the load.
        assert_eq!(feeder_trip(81.0, 84.0, false), 90.0);
    }

    /// PEC 2017 4.30.4.2(C)(1): the Table 4.30.4.2 250 %, or the next standard rating up
    /// (Exception No. 1); an inverse time breaker increased past that for starting
    /// (Exception No. 2(c)) may not exceed 400 % of a full-load current of 100 A or less,
    /// 300 % above 100 A.
    #[test]
    fn an_overridden_motor_breaker_is_capped_by_4_30_4_2_c_1_exception_2_c() {
        // 28 A: 400 % = 112 A; 110 A is fine, 125 A is not.
        assert_eq!(motor_breaker_error(110.0, 28.0, 1.0, None), None);
        assert!(motor_breaker_error(125.0, 28.0, 1.0, None).is_some_and(|w| w.contains("400 %")));
        // 120 A: 300 % = 360 A; 350 A is fine, 400 A is not.
        assert_eq!(motor_breaker_error(350.0, 120.0, 1.0, None), None);
        assert!(motor_breaker_error(400.0, 120.0, 1.0, None).is_some_and(|w| w.contains("300 %")));
        // 2 A: 400 % is 8 A, but Exception No. 1 allows the next rating up from 250 %, 15 A.
        assert_eq!(motor_breaker_error(15.0, 2.0, 1.0, None), None);
        assert!(motor_breaker_error(20.0, 2.0, 1.0, None).is_some());
    }

    /// PEC 2017 Table 4.30.4.2 (PDF p.379), inverse time breaker column: 250 % for
    /// single-phase, polyphase other than wound-rotor, squirrel cage, design B
    /// energy-efficient and synchronous motors; 150 % for wound-rotor.
    #[test]
    fn a_wound_rotor_motor_takes_150_percent_table_4_30_4_2() {
        // 34 A: 250 % = 85 A → 90 A; 150 % = 51 A → 60 A (4.30.4.2(C)(1) Exception No. 1),
        // both above the 4.30.2.4 load of 34 × 1.25 = 42.5 A.
        assert_eq!(inverse_time_factor(None), 2.5);
        assert_eq!(inverse_time_factor(Some(DESIGN_B_ENERGY_EFFICIENT)), 2.5);
        assert_eq!(inverse_time_factor(Some(WOUND_ROTOR)), 1.5);
        assert_eq!(motor_trip(34.0, 1.0, None), 90.0);
        assert_eq!(motor_trip(34.0, 1.0, Some(DESIGN_D)), 90.0);
        assert_eq!(motor_trip(34.0, 1.0, Some(WOUND_ROTOR)), 60.0);
        // Two 34 A wound-rotor motors: 60 A + 34 A = 94 A ceiling (4.30.4.3(C)(4)), load
        // 34 × 2.25 = 76.5 A: 90 A.
        assert_eq!(motor_trip(34.0, 2.0, Some(WOUND_ROTOR)), 90.0);
    }

    #[test]
    fn a_wound_rotor_motor_gets_no_exception_1_room_from_250_percent() {
        // 490 A: Exception No. 2(c) caps at 300 % = 1470 A. Exception No. 1 lifts a squirrel
        // cage motor to the rating next above 250 % (1225 A → 1600 A); a wound-rotor one
        // only above 150 % (735 A → 800 A), so 1600 A is past its limit.
        assert_eq!(motor_breaker_error(1600.0, 490.0, 1.0, None), None);
        assert!(motor_breaker_error(1600.0, 490.0, 1.0, Some(WOUND_ROTOR))
            .is_some_and(|w| w.contains("1470 A")));
    }

    /// PEC 2017 2.40.1.4: a breaker protects its conductors at their ampacity; (B) allows
    /// the next standard rating up to 800 A, not on a multioutlet receptacle circuit
    /// ((B)(1)); (C) over 800 A the ampacity must reach the rating; (D) caps 2.0, 3.5 and
    /// 5.5 mm² copper at 15, 20 and 30 A.
    #[test]
    fn an_overridden_breaker_must_protect_its_conductors_per_2_40_1_4() {
        // 3.5 mm² at 60 °C is 20 A: a 60 A breaker on it is flagged by (D).
        assert!(protection_error(60.0, 3.5, Some(20.0), None)
            .is_some_and(|w| w.contains("2.40.1.4(D)")));
        assert_eq!(protection_error(20.0, 3.5, Some(20.0), None), None);
        assert!(protection_error(20.0, 2.0, Some(25.0), None).is_some_and(|w| w.contains("15 A")));
        // (B): 92 A ampacity is no standard rating; the next one up, 100 A, is allowed,
        // 110 A is not, and none on a multioutlet receptacle circuit.
        assert_eq!(protection_error(100.0, 30.0, Some(92.0), None), None);
        assert!(protection_error(110.0, 30.0, Some(92.0), None)
            .is_some_and(|w| w.contains("2.40.1.4(B)")));
        assert!(protection_error(100.0, 30.0, Some(92.0), Some("2.40.1.4(B)(1)")).is_some());
        // An ampacity that is a standard rating has no next size up: 100 A on 90 A? 90 A is
        // standard, so 100 A is flagged.
        assert!(protection_error(100.0, 30.0, Some(90.0), None).is_some());
        // (C): 1000 A on 960 A of conductors is flagged; on 1000 A it is not.
        assert!(protection_error(1000.0, 500.0, Some(960.0), None)
            .is_some_and(|w| w.contains("2.40.1.4(C)")));
        assert_eq!(protection_error(1000.0, 500.0, Some(1000.0), None), None);
        // No ampacity to check against: nothing said.
        assert_eq!(protection_error(60.0, 30.0, None, None), None);
    }
}

/// Every expectation below is worked by hand from PEC 2017 Table 3.10.2.6(B)(16) (p. 174),
/// Table 3.10.2.6(B)(2)(a) (p. 170) and Table 3.10.2.6(B)(3)(a) (p. 172): a conductor must
/// meet its terminations (1.10.1.15(C)(1)) and, separately, its conditions of use
/// (3.10.2.6(B)), as App. D Ex. D21 sets out.
mod conductor_size_pec_2017_3_10_2_6_b_and_1_10_1_14_c_1 {
    use super::*;

    #[test]
    fn circuits_of_100_a_or_less_terminate_on_the_60_c_column() {
        // 1.10.1.15(C)(1)(a)
        for (at, size) in [
            (15.0, 2.0),
            (20.0, 3.5),
            (30.0, 5.5),
            (40.0, 8.0),
            (60.0, 22.0), // 14 mm² is 55 A at 60 °C
            (85.0, 30.0),
            (100.0, 38.0),
        ] {
            assert_eq!(conductor_size(panel(at)), size, "{at} A");
        }
    }

    #[test]
    fn circuits_over_100_a_terminate_on_the_75_c_column() {
        // 1.10.1.15(C)(1)(b): 38 mm² is 115 A at 75 °C, 50 mm² 140 A, 60 mm² 155 A.
        for (at, size) in [
            (110.0, 38.0),
            (125.0, 50.0),
            (150.0, 60.0),
            (200.0, 100.0),
            (400.0, 325.0),
        ] {
            assert_eq!(conductor_size(panel(at)), size, "{at} A");
        }
    }

    #[test]
    fn correction_applies_to_the_conductor_rating_capped_at_its_termination() {
        // THHN at 40 °C: 3.5 mm² is 30 A × 0.91 = 27.3 A, and terminates at 20 A (60 °C).
        assert_eq!(conductor_size(at_ambient(20.0, Rating::C90, 40.0)), 3.5);
        // THHN at 33 °C: 38 mm² is 130 A × 0.96 = 124.8 A, and terminates at 100 A.
        assert_eq!(conductor_size(at_ambient(100.0, Rating::C90, 33.0)), 38.0);
        // THHN at 55 °C: 5.5 mm² is 40 A × 0.76 = 30.4 A ≥ 30 A.
        assert_eq!(conductor_size(at_ambient(30.0, Rating::C90, 55.0)), 5.5);
        // THHN at 60 °C: 5.5 mm² is 40 A × 0.71 = 28.4 A; 8.0 mm² is 55 A × 0.71 = 39.05 A.
        assert_eq!(conductor_size(at_ambient(30.0, Rating::C90, 60.0)), 8.0);
    }

    #[test]
    fn a_cool_ambient_never_lifts_a_conductor_past_its_termination() {
        // 20 °C: 3.5 mm² THHN is 30 A × 1.08 = 32.4 A where it runs but only 20 A at its
        // 60 °C terminations, short of a 17 A motor's 125 % (21.25 A); 5.5 mm² gives 30 A.
        let motor = ConductorInput {
            sizing: Sizing::Load(THREE_P_MOTOR_RATED_CURRENT),
            current: 17.0,
            at: ampere_trip(17.0, Some(THREE_P_MOTOR_RATED_CURRENT), true, false, 1.0),
            ..at_ambient(0.0, Rating::C90, 20.0)
        };
        assert_eq!(motor.at, 45.0);
        assert_eq!(conductor_size(motor), 5.5);
    }

    /// PEC 2017 1.10.1.15(C)(1)(a)(4) (PDF p.45): on a circuit of 100 A or less, a motor
    /// marked design B, C or D may use conductors rated 75 °C or more at their 75 °C ampacity.
    #[test]
    fn a_design_b_c_or_d_motor_terminates_at_75_c_1_10_1_14_c_1_a_4() {
        // 34 A on a 90 A breaker needs 42.5 A (4.30.2.2). At 60 °C 8.0 mm² is 40 A, so 14 mm²
        // (55 A); at 75 °C 8.0 mm² is 50 A.
        let motor = ConductorInput {
            sizing: Sizing::MotorFeeder,
            current: 42.5,
            ..panel(90.0)
        };
        assert_eq!(conductor_size(motor), 14.0);
        let design = ConductorInput {
            design_letter: true,
            ..motor
        };
        assert_eq!(conductor_size(design), 8.0);
        assert_eq!(allowable_ampacity(8.0, design), Some(50.0));
        assert_eq!(
            conductor_size(ConductorInput {
                rating: Rating::C75,
                ..design
            }),
            8.0
        );
        // TW is rated 60 °C, so (a)(4) does not apply: still 14 mm².
        assert_eq!(
            conductor_size(ConductorInput {
                rating: Rating::C60,
                ..design
            }),
            14.0
        );
    }

    #[test]
    fn tw_takes_the_60_c_column_and_factors() {
        // TW at 40 °C (0.82): 5.5 mm² is 30 A × 0.82 = 24.6 A < 25 A; 8.0 mm² is 32.8 A.
        assert_eq!(conductor_size(at_ambient(25.0, Rating::C60, 40.0)), 8.0);
        assert_eq!(Rating::of(Some("TW-Cu")), Rating::C60);
    }

    #[test]
    fn tw_cannot_terminate_a_circuit_over_100_a() {
        // 1.10.1.15(C)(1)(b) takes conductors rated 75 °C or more; THWN gives 38 mm² (115 A).
        assert_eq!(conductor_size(at_ambient(110.0, Rating::C60, 30.0)), -1.0);
        assert_eq!(conductor_size(at_ambient(110.0, Rating::C75, 30.0)), 38.0);
    }

    #[test]
    fn thwn_takes_the_75_c_column_and_factors() {
        // THWN at 40 °C (0.88): 5.5 mm² is 35 A × 0.88 = 30.8 A, terminating at 30 A.
        assert_eq!(conductor_size(at_ambient(25.0, Rating::C75, 40.0)), 5.5);
        assert_eq!(Rating::of(Some("THWN-Cu")), Rating::C75);
        assert_eq!(Rating::of(Some("THWN-2-Cu")), Rating::C90);
        assert_eq!(Rating::of(Some("THHN-Cu")), Rating::C90);
    }

    #[test]
    fn no_conductor_where_the_correction_table_shows_a_dash() {
        assert_eq!(conductor_size(at_ambient(15.0, Rating::C60, 56.0)), -1.0);
        assert_eq!(conductor_size(at_ambient(15.0, Rating::C75, 71.0)), -1.0);
        assert_eq!(conductor_size(at_ambient(15.0, Rating::C90, 86.0)), -1.0);
    }

    #[test]
    fn no_conductor_past_the_table() {
        // 500 mm² terminates at 530 A (75 °C): a 600 A circuit on one set needs more sets.
        assert_eq!(conductor_size(panel(600.0)), -1.0);
    }

    #[test]
    fn app_d_ex_d9_25_hp_motor_at_40_c_on_14_mm2_thw() {
        // D9 (p. 1052): 34 A × 1.25 = 42 A on a 100 A ITD breaker; "Use three 14 mm² THW
        // wires. Ampacity of 14 mm² THW at 40°C ambient is 65 Amperes x 0.88 = 57.2 Amperes."
        // THW is in the 75 °C column. 8.0 mm² fails at its 60 °C terminations (40 A).
        assert!(corrected_ampacity(14.0, Rating::C75, 40.0, 1.0)
            .is_some_and(|a| (a - 57.2).abs() < 1e-9));
        let motor = ConductorInput {
            sizing: Sizing::Load(THREE_P_MOTOR_RATED_CURRENT),
            current: 34.0,
            at: 100.0,
            ..at_ambient(0.0, Rating::C75, 40.0)
        };
        assert_eq!(conductor_size(motor), 14.0);
    }

    #[test]
    fn six_conductors_at_80_percent_table_3_10_2_6_b_3_a() {
        // 30 A on 6 conductors: 5.5 mm² THHN is 40 A × 0.8 = 32 A, and terminates at 30 A.
        let input = ConductorInput {
            qty: 6.0,
            ..panel(30.0)
        };
        assert_eq!(conductor_size(input), 5.5);
        // 45 A: 8.0 mm² is 55 A × 0.8 = 44 A, short; 14 mm² is 60 A.
        assert_eq!(conductor_size(ConductorInput { at: 45.0, ..input }), 14.0);
    }

    /// 3.10.2.6(B)(3)(a) applies whenever more than three current-carrying conductors share
    /// the raceway, and every set of a circuit shares the one conduit heda sizes for it.
    #[test]
    fn the_wye_neutral_is_not_a_current_carrying_conductor() {
        // (B)(5)(a): one set of a 4-wire wye feeder is 3 conductors, no adjustment, so 125 A
        // takes 50 mm² (150 A at 90 °C, terminating at 140 A); at 80 % it would be 60 mm².
        let feeder = ConductorInput {
            qty: 4.0,
            ..panel(125.0)
        };
        assert_eq!(conductor_size(feeder), 50.0);
    }

    #[test]
    fn parallel_sets_in_one_raceway_are_adjusted() {
        // 2 sets × 2 wires = 4 conductors, 80 %: 100 A a set; 30 mm² is 115 A × 0.8 = 92 A,
        // 38 mm² would carry it, but 3.10.2.1(H)(1) parallels only 50 mm² and larger.
        let two_wire = ConductorInput {
            sets: 2.0,
            ..panel(200.0)
        };
        assert_eq!(conductor_size(two_wire), 50.0);
        // 2 sets of a wye feeder = 6 conductors, 80 %: 125 A a set; 50 mm² is 120 A.
        let wye = ConductorInput {
            sets: 2.0,
            qty: 4.0,
            ..panel(250.0)
        };
        assert_eq!(conductor_size(wye), 60.0);
        // 3 sets × 3 wires = 9 conductors, 70 %: 150 A a set; 80 mm² is 205 A × 0.7 = 143.5 A.
        let three_wire = ConductorInput {
            sets: 3.0,
            qty: 3.0,
            ..panel(450.0)
        };
        assert_eq!(conductor_size(three_wire), 100.0);
    }

    /// PEC 2017 3.10.2.1(H)(1): conductors in parallel only in sizes 50 mm² and larger.
    #[test]
    fn parallel_sets_are_50_mm2_or_larger_per_3_10_2_1_h_1() {
        // 2 sets for 20 A: 2.0 mm² would carry 10 A a set; parallel, 50 mm² at the least.
        let small = ConductorInput {
            sets: 2.0,
            ..panel(20.0)
        };
        assert_eq!(conductor_size(small), 50.0);
        // One set has no such floor: 3.5 mm² terminates at 20 A (60 °C).
        assert_eq!(conductor_size(panel(20.0)), 3.5);
    }

    #[test]
    fn small_motors_take_2_0_mm2_per_4_30_2_2_g() {
        // Table 4.30.14.2: 1/2 hp at 230 V is 4.9 A; 125 % is 6.125 A, and 2.0 mm² carries
        // 15 A at its 60 °C terminations. Its 15 A breaker (250 % is 12.25 A) may exceed
        // what 2.40.1.4(D) allows 2.0 mm², since Table 2.40.1.4(G) sends motors to 4.30.
        let motor = ConductorInput {
            sizing: Sizing::Load(ONE_P_MOTOR_HORSE_POWER),
            current: 4.9,
            at: 15.0,
            ..panel(0.0)
        };
        assert_eq!(conductor_size(motor), 2.0);
    }
}

#[test]
fn egc_pec_2017_table_2_50_6_13_copper() {
    for (at, size) in [
        (15.0, 2.0),
        (20.0, 3.5),
        (30.0, 5.5),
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
    ] {
        assert_eq!(egc_size(at), Egc::Size(size), "{at} A");
    }
    assert_eq!(
        egc_size(6001.0),
        Egc::Error,
        "above 6000 A is outside the table"
    );
}

mod conduit_size_pec_2017_ch_10_tables_10_1_1_1_10_1_1_4_and_10_1_1_5 {
    use super::*;

    #[test]
    fn note_7_rounds_0_8_and_up() {
        // 56 / 6.2 = 9.03 → 9; 105 / 13.9 = 7.55 → 7; 48 / 10 = 4.8 → 5; 47.9 / 10 → 4
        assert_eq!(max_conductors_in_area(56.0, 6.2), 9.0);
        assert_eq!(max_conductors_in_area(105.0, 13.9), 7.0);
        assert_eq!(max_conductors_in_area(48.0, 10.0), 5.0);
        assert_eq!(max_conductors_in_area(47.9, 10.0), 4.0);
    }

    #[test]
    fn three_2_0_mm2_fit_15_mm() {
        // 3 × 6.2 = 18.6 mm² ≤ 56 mm² (40 % of 15 mm)
        assert_eq!(
            conduit_size(2.0, 3.0, Rating::C90, None),
            Conduit::Size(15.0)
        );
    }

    #[test]
    fn two_3_5_mm2_use_the_31_percent_column() {
        assert_eq!(
            conduit_size(3.5, 2.0, Rating::C90, None),
            Conduit::Size(15.0)
        );
    }

    #[test]
    fn one_conductor_uses_the_53_percent_column() {
        // 236 / 254.5 = 0.93 ≥ 0.8 → 125 mm² in 25 mm; 236 / 298.6 = 0.79 → 150 mm² needs 32 mm
        assert_eq!(
            conduit_size(125.0, 1.0, Rating::C90, None),
            Conduit::Size(25.0)
        );
        assert_eq!(
            conduit_size(150.0, 1.0, Rating::C90, None),
            Conduit::Size(32.0)
        );
    }

    #[test]
    fn five_and_six_14_mm2() {
        assert_eq!(
            conduit_size(14.0, 5.0, Rating::C90, None),
            Conduit::Size(25.0)
        );
        assert_eq!(
            conduit_size(14.0, 6.0, Rating::C90, None),
            Conduit::Size(32.0)
        );
    }

    #[test]
    fn four_100_mm2_need_65_mm() {
        // 742 / 208.7 = 3.56 → 3 (50 mm too small); 1064 / 208.7 = 5.1 → 65 mm
        assert_eq!(
            conduit_size(100.0, 4.0, Rating::C90, None),
            Conduit::Size(65.0)
        );
    }

    #[test]
    fn sizes_missing_from_table_10_1_1_5_take_the_next_larger_area() {
        assert_eq!(
            conduit_size(175.0, 4.0, Rating::C90, None),
            conduit_size(200.0, 4.0, Rating::C90, None)
        );
        assert_eq!(
            conduit_size(400.0, 4.0, Rating::C90, None),
            conduit_size(500.0, 4.0, Rating::C90, None)
        );
    }

    #[test]
    fn tw_insulated_conductors_use_the_tw_areas() {
        // TW 5.5 mm² is 15.9 mm²; 4 conductors = 63.6 mm² > the 56 mm² a 15 mm PVC 80
        // carries for over two, so 20 mm; THHN, 13.9 mm² each, needs only 15 mm.
        assert_eq!(
            conduit_size(5.5, 4.0, Rating::C60, None),
            Conduit::Size(20.0)
        );
        assert_eq!(
            conduit_size(5.5, 4.0, Rating::C90, None),
            Conduit::Size(15.0)
        );
        assert_eq!(
            conduit_size(2.0, 1.0, Rating::C60, None),
            Conduit::Size(15.0)
        );
        assert_eq!(
            conduit_size(500.0, 8.0, Rating::C60, None),
            Conduit::Size(-1.0)
        );
    }

    /// Ch. 10 Table 10.1.1.1 (PDF 957, printed 932) Note 3: the EGC counts with its actual
    /// dimensions; Note 6: different sizes take actual areas; Note 7 rounds only a set all
    /// of the same size. Three 5.5 mm² THHN and a 5.5 mm² TW EGC (Table 10.1.1.5) fill
    /// 3 × 13.9 + 15.9 = 57.6 mm², past the 56 mm² of 15 mm Schedule 80 (Table 10.1.1.4,
    /// over 2 at 40 %): 20 mm. Four THHN of one area (13.9 each, 55.6 mm²) still fit 15 mm.
    #[test]
    fn the_egc_counts_with_its_own_area() {
        use heda_core::tables::{CONDUIT_FILL_AREAS, THHN_CONDUCTOR_AREAS, TW_CONDUCTOR_AREAS};
        let area = |table: &[(f64, f64)]| table.iter().find(|(s, _)| *s == 5.5).unwrap().1;
        let fill = 3.0 * area(&THHN_CONDUCTOR_AREAS) + area(&TW_CONDUCTOR_AREAS);
        assert!(fill > CONDUIT_FILL_AREAS[0].3 && fill <= CONDUIT_FILL_AREAS[1].3);
        let egc = |size, rating| Some((size, rating));
        assert_eq!(
            conduit_size(5.5, 3.0, Rating::C90, egc(5.5, Rating::C60)),
            Conduit::Size(20.0)
        );
        assert_eq!(
            conduit_size(5.5, 3.0, Rating::C90, egc(5.5, Rating::C90)),
            Conduit::Size(15.0)
        );
        // A smaller EGC: 3 × 13.9 + 9.1 (2.0 mm² TW) = 50.8 mm², 15 mm.
        assert_eq!(
            conduit_size(5.5, 3.0, Rating::C90, egc(2.0, Rating::C60)),
            Conduit::Size(15.0)
        );
        // On a row: the EGC's own size and insulation (TW-Cu, defaults.rs, on every opened node).
        let row = |egc_insulation: &str| {
            let mut circuit = serde_json::json!({ "id": "L", "node_type": "load",
                "parent_id": "root", "circuit_number": 1, "conductor_sets": 1,
                "conductor_qty": 3, "overrided_conductor_size": 5.5, "overrided_egc_size": 5.5,
                "load_data": { "load_type": THREE_P_EQUIPMENT, "quantity": 1, "varies": 5000 } });
            circuit["egc_insulation"] = serde_json::json!(egc_insulation);
            let tree = vec![
                serde_json::json!({ "id": "root", "node_type": "root",
                    "highest_unit_form": { "phase": "three_phase_wye", "is_service": false } }),
                circuit,
            ];
            let mut session = heda_core::session::Session::default();
            session.open(serde_json::json!({}), tree).unwrap().rows["L"].conduit_size
        };
        assert_eq!(row("TW-Cu"), Conduit::Size(20.0));
        assert_eq!(row("THHN-Cu"), Conduit::Size(15.0));
    }

    #[test]
    fn too_many_and_unknown_sizes() {
        // 6605 / 870.9 = 7.58 → 7 conductors of 500 mm² at most
        assert_eq!(
            conduit_size(500.0, 7.0, Rating::C90, None),
            Conduit::Size(150.0)
        );
        assert_eq!(
            conduit_size(500.0, 8.0, Rating::C90, None),
            Conduit::Size(-1.0)
        );
        assert_eq!(
            conduit_size(300.0, 4.0, Rating::C90, None),
            Conduit::Text("Invalid conductor size")
        );
        assert_eq!(
            conduit_size(600.0, 4.0, Rating::C90, None),
            Conduit::Text("Error")
        );
    }
}

mod allowable_ampacity_pec_2017_1_3_2_1_g_3_d {
    use super::*;

    #[test]
    fn a_20_a_circuit_is_held_to_the_60_c_termination_column() {
        // 3.5 mm² THHN: Table 3.10.2.6(B)(16) 90 °C 30 A, but at 20 A (≤ 100 A)
        // 1.10.1.15(C)(1)(a) allows the 60 °C 20 A.
        assert_eq!(allowable_ampacity(3.5, panel(20.0)), Some(20.0));
    }

    #[test]
    fn corrects_for_ambient_and_raceway_fill_then_adds_the_sets() {
        // 60 mm² THHN, 2 sets of a 4-wire wye feeder at 35 °C under a 225 A breaker:
        // 2 × 3 = 6 current-carrying conductors → 0.8 (Table 3.10.2.6(B)(3)(a));
        // 35 °C → 0.96 at 90 °C (Table 3.10.2.6(B)(2)(a)): 170 × 0.96 × 0.8 = 130.56 A,
        // below the 75 °C termination's 155 A (1.10.1.15(C)(1)(b)); × 2 sets = 261.12 A.
        let input = ConductorInput {
            sets: 2.0,
            qty: 4.0,
            ambient_temp: 35.0,
            ..panel(225.0)
        };
        assert_eq!(allowable_ampacity(60.0, input), Some(261.12));
    }

    #[test]
    fn has_none_where_the_code_gives_no_value() {
        // TW over 100 A: the 75 °C termination admits no 60 °C conductor.
        assert_eq!(
            allowable_ampacity(60.0, at_ambient(150.0, Rating::C60, 30.0)),
            None
        );
        // No conductor fits (-1) or an unlisted size.
        assert_eq!(allowable_ampacity(-1.0, panel(20.0)), None);
        assert_eq!(allowable_ampacity(4.0, panel(20.0)), None);
    }
}

mod egc_increased_pec_2017_2_50_6_13_b {
    use super::*;

    #[test]
    fn grows_with_the_area_of_upsized_ungrounded_conductors() {
        // 60 A: Table 2.50.6.13 gives 5.5 mm². 22 mm² carries it, upsized to 38 mm² for
        // voltage drop: 5.5 × 38 / 22 = 9.5 mm², so the next standard size, 14 mm².
        assert_eq!(egc_increased(5.5, 38.0, 22.0), 14.0);
        // 20 A: 3.5 mm² EGC with 3.5 mm² minimum, upsized to 5.5: 3.5 × 5.5 / 3.5 = 5.5.
        assert_eq!(egc_increased(3.5, 5.5, 3.5), 5.5);
    }

    #[test]
    fn keeps_the_table_size_when_the_conductors_are_not_upsized() {
        assert_eq!(egc_increased(5.5, 22.0, 22.0), 5.5);
        // An override below the minimum never shrinks the EGC under the table.
        assert_eq!(egc_increased(5.5, 14.0, 22.0), 5.5);
        // No minimum (nothing in Table 3.10.2.6(B)(16) carries the load): the table size.
        assert_eq!(egc_increased(5.5, 38.0, -1.0), 5.5);
    }

    /// 2.50.6.13(A): "in no case shall they be required to be larger than the circuit
    /// conductors", which (D)(1) applies to motor circuits too.
    #[test]
    fn a_motor_egc_is_never_larger_than_its_conductors() {
        // ¾ hp, 230 V: 6.9 A (Table 4.30.14.2). Breaker 250 % = 17.25 A → 20 A, so Table
        // 2.50.6.13 gives 3.5 mm²; the conductor carries 125 % = 8.63 A on 2.0 mm².
        assert_eq!(egc_increased(3.5, 2.0, 2.0), 2.0);
    }

    #[test]
    fn need_not_be_larger_than_the_circuit_conductors() {
        // 14 × 100 / 22 = 63.6 mm², so 80 mm², under the 100 mm² circuit conductors.
        // 30 × 60 / 22 = 81.8 mm² would be 100 mm², but 2.50.6.13(A) never requires an
        // EGC larger than the circuit conductors: 60 mm².
        assert_eq!(egc_increased(14.0, 100.0, 22.0), 80.0);
        assert_eq!(egc_increased(30.0, 60.0, 22.0), 60.0);
    }
}

/// PEC 2017 3.10.2.1(H)(1): an engineer's conductor below 50 mm² on more than one set is
/// not permitted in parallel, so the row says so (the size stays as set).
mod parallel_override_pec_2017_3_10_2_1_h_1 {
    use heda_core::session::Session;
    use serde_json::{json, Value};

    fn warning(sets: u32, overridden: f64) -> Option<String> {
        let tree: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
            json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": sets, "conductor_qty": 2,
                "overrided_conductor_size": overridden,
                "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 2000 } }),
        ];
        let mut session = Session::default();
        let all = session.open(json!({}), tree).unwrap();
        let row = &all.rows["L"];
        assert_eq!(row.conductor_size, overridden);
        row.conductor_warning.clone()
    }

    #[test]
    fn two_sets_of_38_mm2_are_flagged() {
        assert!(warning(2, 38.0).is_some_and(|w| w.contains("3.10.2.1(H)(1)")));
    }

    #[test]
    fn two_sets_of_50_mm2_or_one_set_of_38_mm2_are_not() {
        assert_eq!(warning(2, 50.0), None);
        assert_eq!(warning(1, 38.0), None);
    }
}

/// The overrides the engineer sets are checked on the row: PEC 2017 2.40.1.4 for the
/// breaker against its conductors, 4.30.4.2(C)(1) Exception No. 2(c) for a motor's breaker.
mod override_checks {
    use heda_core::load_schedule::LoadRow;
    use heda_core::session::Session;
    use serde_json::{json, Value};

    fn row(load: Value) -> LoadRow {
        let tree: Vec<Value> = vec![
            json!({ "id": "root", "node_type": "root",
                "highest_unit_form": { "phase": "one_phase", "is_service": false } }),
            json!({ "id": "L", "node_type": "load", "parent_id": "root", "circuit_number": 1,
                "conductor_sets": 1, "conductor_qty": 2 }),
        ];
        let mut tree = tree;
        tree[1]
            .as_object_mut()
            .unwrap()
            .extend(load.as_object().unwrap().clone());
        let mut session = Session::default();
        let all = session.open(json!({}), tree).unwrap();
        all.rows["L"].clone()
    }

    #[test]
    fn a_60_a_breaker_on_3_5_mm2_is_flagged_by_2_40_1_4_d() {
        let lights = json!({ "overrided_at": 60, "overrided_conductor_size": 3.5,
            "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 2000 } });
        let row = row(lights);
        assert_eq!(row.at, 60.0);
        assert!(row
            .conductor_warning
            .is_some_and(|w| w.contains("2.40.1.4(D)")));
    }

    #[test]
    fn computed_sizes_are_not_flagged() {
        let lights =
            json!({ "load_data": { "load_type": "lighting_load", "quantity": 1, "varies": 2000 } });
        assert_eq!(row(lights).conductor_warning, None);
    }

    #[test]
    fn an_overridden_motor_breaker_past_400_percent_is_flagged() {
        // Table 4.30.14.2: 3 hp, 230 V, 17 A; 400 % = 68 A, so 70 A is past it, 60 A is not.
        let motor = |at: u32| {
            json!({ "overrided_at": at,
                "load_data": { "load_type": "one_phase_motor_horse_power", "quantity": 1, "varies": 17 } })
        };
        assert!(row(motor(70))
            .breaker_warning
            .is_some_and(|w| w.contains("4.30.4.2(C)(1)")));
        assert_eq!(row(motor(60)).breaker_warning, None);
    }
}

/// PEC 2017 2.40.1.4(B) (PDF p. 106-107, printed 83-84): where a conductor's ampacity is no
/// standard rating, the next higher standard rating is permitted up to 800 A (not on a
/// multioutlet circuit supplying receptacles); (C) over 800 A the ampacity must reach the
/// rating. The conductor then carries the load, not the breaker rating.
mod next_size_up_pec_2017_2_40_1_4_b {
    use super::*;

    /// The circuit of App. D's examples: a load of `current` A on a breaker of `at`, the
    /// conductor allowed the next rating up.
    fn load(current: f64, at: f64) -> ConductorInput<'static> {
        ConductorInput {
            sizing: Sizing::Load(THREE_P_EQUIPMENT),
            current,
            next_up: true,
            nonlinear_neutral: false,
            ..panel(at)
        }
    }

    #[test]
    fn app_d_d12_takes_14_mm2_on_a_60_a_breaker() {
        // App. D Ex. D12 (PDF p. 1080, printed 1054): 30 kVA regulator, 50 A full load, 14 mm²
        // THW on a 60 A breaker: 14 mm² is 55 A at 60 °C, and 60 A is the next rating up.
        assert_eq!(conductor_size(load(50.0, 60.0)), 14.0);
        // Sized on the breaker, 60 A needs 22 mm² (70 A).
        assert_eq!(conductor_size(panel(60.0)), 22.0);
    }

    #[test]
    fn app_d_d20_takes_50_mm2_on_a_150_a_breaker() {
        // App. D Ex. D20 (PDF p. 1086, printed 1060): 127 A feeder, 150 A device, 50 mm² Cu at
        // 75 °C terminations, 140 A, to which 150 A is the next rating up.
        assert_eq!(conductor_size(load(127.4, 150.0)), 50.0);
        assert_eq!(conductor_size(panel(150.0)), 60.0);
    }

    #[test]
    fn an_ampacity_equal_to_the_load_carries_it() {
        // 357 A in 3 sets of 3 (9 current-carrying, 70 %, Table 3.10.2.6(B)(3)(a), PDF
        // p. 195): 60 mm² is 170 A × 0.7 = 119 A per set (Table 3.10.2.6(B)(16), PDF p. 197),
        // exactly the 119 A each set carries, and 400 A is the next rating above 357 A
        // (2.40.1.4(B)). The float product 118.99999999999999 must not push it to 80 mm².
        let input = ConductorInput {
            sets: 3.0,
            qty: 3.0,
            ..load(357.0, 400.0)
        };
        assert_eq!(conductor_size(input), 60.0);
    }

    #[test]
    fn the_breaker_stays_within_the_next_rating_above_the_ampacity() {
        // A 110 A breaker on a 50 A load terminates at 75 °C (over 100 A): 30 mm² is 100 A,
        // a standard rating with no next size up; 38 mm² is 115 A.
        assert_eq!(conductor_size(load(50.0, 110.0)), 38.0);
        // (D): 2.0 mm² is protected at 15 A at most, whatever its ampacity.
        assert_eq!(conductor_size(load(14.0, 20.0)), 3.5);
    }

    #[test]
    fn over_800_a_the_ampacity_reaches_the_rating() {
        // (C): 1000 A on a 700 A load needs 1000 A of conductors: 3 sets of 250 mm² at
        // 75 °C (3 × 335 = 1005 A, within 3.10.2.6(B)(16)), not the 700 A two sets carry.
        let three_sets = ConductorInput {
            sets: 3.0,
            ..load(700.0, 1000.0)
        };
        let sized = conductor_size(three_sets);
        assert_eq!(
            allowable_ampacity(sized, three_sets).map(|a| a >= 1000.0),
            Some(true)
        );
        assert!(
            protection_error(1000.0, sized, allowable_ampacity(sized, three_sets), None).is_none()
        );
    }

    #[test]
    fn at_the_800_a_limit_and_past_it() {
        // (B) to 800 A: 760 A on 2 sets × 3 wires (80 % adjustment, Table
        // 3.10.2.6(B)(3)(a)): 325 mm² is 490 × 0.8 = 392 A a set, 784 A in all, and
        // 800 A is the next rating above that ampacity.
        let two_sets = ConductorInput {
            sets: 2.0,
            qty: 3.0,
            ..load(760.0, 800.0)
        };
        assert_eq!(conductor_size(two_sets), 325.0);
        assert_eq!(allowable_ampacity(325.0, two_sets), Some(784.0));
        // (C) over 800 A: 820 A needs 1000 A of conductors. On 3 sets, 325 mm² at
        // 70 % (9 current-carrying) is 343 A a set, 1029 A in all. On 2 sets even
        // the largest size falls short (500 mm²: 595 × 0.8 = 476 A a set, 952 A),
        // so no conductor is sized.
        let three_sets = ConductorInput {
            sets: 3.0,
            qty: 3.0,
            ..load(820.0, 1000.0)
        };
        assert_eq!(conductor_size(three_sets), 325.0);
        assert_eq!(allowable_ampacity(325.0, three_sets), Some(1029.0));
        let two_sets_1000 = ConductorInput {
            sets: 2.0,
            qty: 3.0,
            ..load(820.0, 1000.0)
        };
        assert_eq!(conductor_size(two_sets_1000), -1.0);
    }
}
