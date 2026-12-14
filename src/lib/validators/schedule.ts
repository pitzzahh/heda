import * as v from 'valibot';
import {
	CIRCUIT_PHASE_FIELD,
	LINE_CURRENT_SCHEMA,
	PAIR_VA_SCHEMA,
	PHASE_VA_SCHEMA
} from './shared.js';

// Computed load-schedule values. The node's stored fields merge in at the type
// level (lib/types), so these schemas hold only what the computation adds.

/** Fields every computed circuit carries, whatever path computed it. */
const COMPUTED_CIRCUIT_ENTRIES = {
	load_description: v.string(),
	voltage: v.number(),
	va: v.number(),
	current: v.number(),
	at: v.number(),
	/** -1 when no conductor of PEC 2017 Table 3.10.2.6(B)(16) meets the circuit. */
	conductor_size: v.number(),
	ampere_frames: v.number(),
	/** What the circuit draws from: A/B/C on 3P-Y, AB/BC/CA on delta (single-phase), or ABC. */
	phase: v.optional(CIRCUIT_PHASE_FIELD),
	/** 3P-Y panels: VA on each phase. */
	phase_va: v.optional(PHASE_VA_SCHEMA),
	/** Delta panels: VA on each line pair. */
	pair_va: v.optional(PAIR_VA_SCHEMA),
	/** Delta panels: current in each line, from the pair currents 120° apart. */
	line_current: v.optional(LINE_CURRENT_SCHEMA),
	/** Three-phase panels: balanced current, VA ÷ (line voltage × 1.732) (PEC 2017 App. D Ex. D6); `current` is the design value. */
	balanced_current: v.optional(v.number()),
	/** Three-phase panels: largest deviation of the phase (or line pair) VA from their average, in % (NEMA MG-1 14.35; PEC 2017 sets none). */
	unbalance: v.optional(v.number()),
	/** Allowable ampacity of the conductors, all sets: the lower of the termination limit (PEC 2017 1.10.1.15(C)) and the corrected ampacity (3.10.2.6(B)); absent where the code gives none. */
	ampacity: v.optional(v.number()),
	/** A motor's largest overload relay rating, from its nameplate current (PEC 2017 4.30.3.2(A)(1)); absent without one. */
	overload: v.optional(v.number()),
	/** Why the engineer's conductor breaks a PEC rule (e.g. 3.10.2.1(H)(1) parallel sets under 50 mm²); absent when it does not. */
	conductor_warning: v.optional(v.string()),
	/** What a rule asks of the conductor by design (e.g. an elevator's 140 % conductors, 6.20.2.3(A)); a note, not an error. */
	conductor_note: v.optional(v.string()),
	/** Why the breaker breaks a PEC rule (e.g. 2.10.2.1 multioutlet ratings); absent when nothing breaks one. */
	breaker_warning: v.optional(v.string()),
	/** What a rule asks of the breaker beyond heda's sizing (e.g. 2.40.7.8 arc-energy reduction at 1200 A, a fire pump feeder's locked-rotor note); a note, not an error. */
	breaker_note: v.optional(v.string()),
	/** Where the load is below what PEC 2017 Article 2.20 Part II calculates it at (e.g. Table 2.20.2.3); absent when it is not. */
	load_warning: v.optional(v.string()),
	/** The fewest breaker poles the circuit takes, one on each ungrounded conductor (PEC 2017 2.40.1.15). */
	min_poles: v.number(),
	/** On a three-phase supply: the VA it puts on each phase (or line pair) in label order, null where none (heda's split; the PEC sets none). */
	phase_loads: v.optional(
		v.tuple([v.nullable(v.number()), v.nullable(v.number()), v.nullable(v.number())])
	)
};

/** One row of the load schedule table (computeNodeLoad). */
export const LOAD_SCHEDULE_ROW_SCHEMA = v.object({
	...COMPUTED_CIRCUIT_ENTRIES,
	circuit_number: v.number(),
	egc_size: v.number(),
	conduit_size: v.number()
});

/** A node resolved for the sidebar and page header (getNodeById). */
export const NODE_BY_ID_RESULT_SCHEMA = v.object({
	...COMPUTED_CIRCUIT_ENTRIES,
	conduit_size: v.union([v.string(), v.number()]),
	egc_size: v.union([v.number(), v.literal('error')])
});
