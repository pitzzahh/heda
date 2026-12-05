import * as v from 'valibot';

/** A circuit's power factor for its voltage drop, over 0 up to 1 (PEC 2017 Table 10.1.1.9 Note 2). */
export const POWER_FACTOR_FIELD = v.pipe(
	v.number('Please enter a power factor.'),
	v.gtValue(0, 'A power factor is above 0.'),
	v.maxValue(1, 'A power factor is at most 1.')
);

/** One computed voltage-drop row, before the load-schedule fields merge in. */
export const VOLTAGE_DROP_RESULT_SCHEMA = v.object({
	from_node_name: v.string(),
	to_node_name: v.string(),
	/** Effective conductor impedance, ohms per 305 m. */
	z: v.number(),
	length: v.number(),
	/** Impedance of this run, ohms. */
	actual_z: v.number(),
	voltage_per_segment: v.number(),
	voltage_at_end_circuit: v.number(),
	voltage_at_receiving_end: v.number(),
	percent_voltage_drop: v.number(),
	/** The 3 % / 5 % recommendations (FPNs) the drop passes. */
	notes: v.optional(v.array(v.string()))
});
