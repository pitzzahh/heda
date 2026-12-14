import type { Node } from '#lib/types/db.js';
import type * as v from 'valibot';
import type {
	DEFAULT_LOAD_SCHEMA,
	DWELLING_CIRCUIT_FIELD,
	GENERIC_PHASE_MAIN_LOAD_SCHEMA,
	LOAD_TYPE_FIELD,
	QUANTITY_LABEL_FIELD,
	VARIES_LABEL_FIELD
} from '#lib/validators/load.js';

export type GenericPhaseMainLoadSchema = v.InferOutput<typeof GENERIC_PHASE_MAIN_LOAD_SCHEMA>;

/** A motor's type and, for a low-speed synchronous one, its power factor, as the load form holds them. */
export type Motor = Pick<GenericPhaseMainLoadSchema, 'motor_type' | 'synchronous_power_factor'>;

export type LoadType = v.InferOutput<typeof LOAD_TYPE_FIELD>;

// has to put required since load_data in NodeDocType is optional
export type Load = Required<NonNullable<Node['load_data']>>;

export type VariesLabel = v.InferOutput<typeof VARIES_LABEL_FIELD>;
export type QuantityLabel = v.InferOutput<typeof QUANTITY_LABEL_FIELD>;

export type DefaultLoad = v.InferOutput<typeof DEFAULT_LOAD_SCHEMA>;

export type DwellingCircuit = v.InferOutput<typeof DWELLING_CIRCUIT_FIELD>;
