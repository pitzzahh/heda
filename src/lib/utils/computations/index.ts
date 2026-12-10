import { default_load_types, default_phases, LOW_SPEED_SYNCHRONOUS } from '#lib/constants.js';
import { getCatalog } from '#lib/core/catalog.js';
import type { MotorTable } from '#lib/types/catalog.js';

/** A motor's type and, for a low-speed synchronous one, its power factor. */
type Motor = { motor_type?: string; synchronous_power_factor?: number };

/**
 * Horsepower → full-load current table of a motor type under a supply: PEC 2017
 * Table 4.30.14.2 (230 V) for single-phase motors, Table 4.30.14.4 at the line
 * voltage for three-phase ones (230 V on delta, else 400 V). Other types have none.
 * A low-speed synchronous `motor` on delta takes the engine's synchronous-type currents at
 * its power factor (Table 4.30.14.4 footnote 1; the catalog's default when none is
 * picked) where that column has them, as the engine sizes it.
 */
export function horsepowerTable(
	load_type: string | undefined,
	supply_phase: string | undefined,
	motor?: Motor
): MotorTable | undefined {
	const { motor_flc, synchronous_power_factors } = getCatalog();
	if (load_type === default_load_types.ONE_P_MOTOR__RATED_HORSE_POWER)
		return motor_flc.one_phase_230;
	if (load_type !== default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER) return undefined;
	if (supply_phase !== default_phases.THREE_PHASE_DELTA) return motor_flc.three_phase_400;
	if (motor?.motor_type !== LOW_SPEED_SYNCHRONOUS) return motor_flc.three_phase_230;
	const synchronous =
		synchronous_power_factors.find((option) => option.value === motor.synchronous_power_factor) ??
		synchronous_power_factors[0];
	return motor_flc.three_phase_230.map(([hp, amps]) => [
		hp,
		synchronous.flc_230.find(([row]) => row === hp)?.[1] ?? amps
	]);
}

/**
 * The full-load current a motor picked by horsepower is stored as, as the text the
 * form stores (`'8'`, `'2.2'`). Undefined for a horsepower the table has no row for.
 */
export function currentOfHorsepower(
	load_type: string | undefined,
	horsepower: string | undefined,
	supply_phase?: string,
	motor?: Motor
): string | undefined {
	const row = horsepowerTable(load_type, supply_phase, motor)?.find(([hp]) => hp === horsepower);
	return row && String(row[1]);
}

/**
 * Motors picked by horsepower are stored as their full-load current; this maps
 * the current back to the horsepower so the picker can show it on edit. Other
 * load types pass through.
 */
export function horsepowerOfCurrent(
	load_type: string | undefined,
	varies: string | undefined,
	supply_phase?: string
): string | undefined {
	const table = horsepowerTable(load_type, supply_phase);
	if (!table || varies === undefined) return varies;
	return table.find(([, amps]) => amps === Number(varies))?.[0];
}

export * from './three-phase.js';
