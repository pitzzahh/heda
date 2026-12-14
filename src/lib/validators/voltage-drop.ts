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
	/** Effective conductor impedance, ohms per 305 m; absent for an unlisted size. */
	z: v.optional(v.number()),
	/** Absent when the run has no length. */
	length: v.optional(v.number()),
	/** Impedance of this run, ohms. The drops are null where a run's length or size is unknown. */
	actual_z: v.nullable(v.number()),
	voltage_per_segment: v.nullable(v.number()),
	voltage_at_end_circuit: v.nullable(v.number()),
	voltage_at_receiving_end: v.nullable(v.number()),
	percent_voltage_drop: v.nullable(v.number()),
	/** The 3 % / 5 % recommendations (FPNs) the drop passes. */
	notes: v.optional(v.array(v.string()))
});
