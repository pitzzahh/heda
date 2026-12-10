import * as v from 'valibot';
import {
	DEFAULT_LOAD_TYPES,
	DWELLING_CIRCUITS,
	default_load_types,
	FIELD_VALIDATION
} from '#lib/constants.js';
import type { ObjectPathItem } from 'valibot';
import {
	AMBIENT_TEMPERATURE_FIELD,
	CIRCUIT_NUMBER_FIELD,
	CONTINUOUS_FIELD,
	LENGTH_FIELD,
	LOAD_DESCRIPTION_FIELD,
	NEAR_ROOF_FIELD,
	QUANTITY_FIELD,
	TERMINAL_TEMPERATURE_FIELD
} from './shared.js';

export const VARIES_LABEL_FIELD = v.picklist([
	'Unit Wattage',
	'Unit VA',
	'Unit Load',
	'Horsepower Rating',
	'Current Rating'
]);

export const QUANTITY_LABEL_FIELD = v.picklist(['Floor area']);

export const LOAD_TYPE_FIELD = v.picklist(
	DEFAULT_LOAD_TYPES.map((option) => option.value),
	'Please select a valid load type.'
);

/** The dwelling-unit circuit of PEC 2017 2.10.1.11(C) a load is, which makes it 20 A. */
export const DWELLING_CIRCUIT_FIELD = v.picklist(
	DWELLING_CIRCUITS.map((option) => option.value),
	'Please select a valid dwelling circuit.'
);

/** A motor's nameplate full-load current, which sizes its overload relay (PEC 2017 4.30.3.2(A)(1)). */
export const NAMEPLATE_CURRENT_FIELD = v.optional(
	v.pipe(v.number('Please enter a valid current.'), v.gtValue(0, 'Must be more than 0 A.'))
);

/** A three-phase motor's type, one of the engine catalog's `motor_types` (PEC 2017 Table 4.30.4.2). */
export const MOTOR_TYPE_FIELD = v.optional(v.string());

/** A low-speed synchronous motor's power factor, one of the engine catalog's `synchronous_power_factors` (PEC 2017 Table 4.30.14.4 footnote 1). */
export const SYNCHRONOUS_POWER_FACTOR_FIELD = v.optional(
	v.pipe(v.number(), v.gtValue(0), v.maxValue(1))
);

/** A general lighting load's occupancy, one of the engine catalog's `occupancies` (PEC 2017 Table 2.20.2.3). */
export const OCCUPANCY_FIELD = v.optional(v.string());

/** The household appliance a load is, one of the engine catalog's `appliances` (PEC 2017 2.20.3.14-2.20.3.16). */
export const APPLIANCE_FIELD = v.optional(v.string());

/** Equipment its own article sizes, one of the engine catalog's `equipment` (PEC 2017 4.40, 4.60, 6.20, 6.30, 6.60, 6.95). */
export const EQUIPMENT_FIELD = v.optional(v.string());

/** A preset in the load description picker. */
export const DEFAULT_LOAD_SCHEMA = v.object({
	description: v.string(),
	varies: v.string(),
	continuous: v.boolean(),
	type: LOAD_TYPE_FIELD,
	dwelling_circuit: v.optional(DWELLING_CIRCUIT_FIELD),
	occupancy: OCCUPANCY_FIELD,
	appliance: APPLIANCE_FIELD
});

const MOTOR_LOAD_TYPES = new Set<string>([
	default_load_types.ONE_P_MOTOR__RATED_HORSE_POWER,
	default_load_types.ONE_P_MOTOR__RATED_CURRENT,
	default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER,
	default_load_types.THREE_P_MOTOR__RATED_CURRENT
]);

export const GENERIC_PHASE_MAIN_LOAD_SCHEMA = v.pipe(
	v.object({
		circuit_number: CIRCUIT_NUMBER_FIELD,
		terminal_temperature: TERMINAL_TEMPERATURE_FIELD,
		ambient_temperature: AMBIENT_TEMPERATURE_FIELD,
		near_roof: NEAR_ROOF_FIELD,
		length: LENGTH_FIELD,
		quantity: QUANTITY_FIELD,
		load_description: LOAD_DESCRIPTION_FIELD,
		varies: v.string('This field is required'),
		continuous: CONTINUOUS_FIELD,
		load_type: LOAD_TYPE_FIELD,
		dwelling_circuit: v.optional(DWELLING_CIRCUIT_FIELD),
		nameplate_current: NAMEPLATE_CURRENT_FIELD,
		/** The nameplate marks a service factor of 1.15 or more, or a rise of 40 °C or less. */
		nameplate_marked: v.optional(v.boolean()),
		motor_type: MOTOR_TYPE_FIELD,
		synchronous_power_factor: SYNCHRONOUS_POWER_FACTOR_FIELD,
		occupancy: OCCUPANCY_FIELD,
		appliance: APPLIANCE_FIELD,
		equipment: EQUIPMENT_FIELD
	}),
	v.rawCheck(({ dataset, addIssue }) => {
		if (!dataset.typed) return;
		const data = dataset.value;
		// PEC 2017 4.30.2.4, 4.30.4.3: a motor row's quantity counts motors on its circuit.
		if (MOTOR_LOAD_TYPES.has(data.load_type) && !Number.isInteger(data.quantity)) {
			addIssue({
				message: 'A motor quantity is a whole number of motors.',
				path: [
					{ type: 'object', origin: 'value', input: data, key: 'quantity', value: data.quantity }
				]
			});
		}
		// Horsepower is picked from a table and replaced by its full-load current on submit.
		if (
			!data ||
			data.load_type === default_load_types.ONE_P_MOTOR__RATED_HORSE_POWER ||
			data.load_type === default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER
		)
			return;
		const path = (key: 'varies'): [ObjectPathItem] => [
			{ type: 'object', origin: 'value', input: data, key, value: data[key] }
		];
		if (!data.varies) {
			addIssue({ message: 'This field is required.', path: path('varies') });
		}
		if (!FIELD_VALIDATION.TEST.ALL_NUMBER(data.varies)) {
			addIssue({ message: 'This field must be a number greater than 0.', path: path('varies') });
		}
	})
);
