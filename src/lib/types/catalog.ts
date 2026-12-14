/** Full-load currents by horsepower, `[horsepower, amperes]` in the table's order. */
export type MotorTable = readonly (readonly [horsepower: string, amperes: number])[];

/** The PEC 2017 choices the engine serves (`Catalog` in `crates/heda-core/src/catalog.rs`). */
export type Catalog = {
	/** Table 2.40.1.6(A), ascending (A). */
	breaker_ratings: readonly number[];
	/** Table 3.10.2.6(B)(16), copper, ascending (mm²). */
	conductor_sizes: readonly number[];
	/** Table 2.50.6.13, copper, ascending (mm²). */
	egc_sizes: readonly number[];
	/** Table 10.1.1.4 trade sizes, ascending (mm). */
	conduit_sizes: readonly number[];
	motor_flc: {
		/** Table 4.30.14.2, 230 V. */
		one_phase_230: MotorTable;
		/** Table 4.30.14.4, 230 V (delta supplies). */
		three_phase_230: MotorTable;
		/** Table 4.30.14.4, 400 V (400Y/230 V supplies). */
		three_phase_400: MotorTable;
	};
	/** A three-phase motor's types (PEC 2017 Table 4.30.4.2, 1.10.1.15(C)(1)(a)(4)), the default first. */
	motor_types: readonly { value: string; label: string }[];
	/** A low-speed synchronous motor's power factors (PEC 2017 Table 4.30.14.4 footnote 1), the default first, each with its 230 V full-load currents. */
	synchronous_power_factors: readonly { value: number; label: string; flc_230: MotorTable }[];
	/** The household appliances of PEC 2017 Article 2.20 Part III a load may be (2.20.3.14-2.20.3.16). */
	appliances: readonly { value: string; label: string }[];
	/** Equipment its own PEC 2017 article sizes; `motor` ones are offered on motor loads only. */
	equipment: readonly { value: string; label: string; motor: boolean }[];
	/** The occupancies of PEC 2017 Table 2.20.2.3 and their unit loads (VA/m²). */
	occupancies: readonly { value: string; label: string; unit_load: number }[];
	/** Whole-degree ambients (°C) up to the last row of Table 3.10.2.6(B)(2)(a). */
	ambient_temps: readonly number[];
	/** Most nodes one copy may create; the copy dialog caps its count by it. */
	max_copy_nodes: number;
	/** The conductor insulations offered, each with its Table 3.10.2.6(B)(16) temperature rating (°C). */
	insulations: readonly { value: string; label: string; temperature_c: number }[];
	/** Table 10.1.1.9's own-column power factor (its Note 2). */
	table_power_factor: number;
	/** Over this breaker rating a 60 °C (TW) conductor is barred at the terminations (1.10.1.15(C)(1)(b)). */
	tw_barred_over_a: number;
};
