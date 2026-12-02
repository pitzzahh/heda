import type * as v from 'valibot';
import type {
	ARC_FLASH_EQUIPMENT_FIELD,
	ARC_FLASH_INPUT_SCHEMA
} from '#lib/validators/arc-flash.js';

export type ArcFlashEquipment = v.InferOutput<typeof ARC_FLASH_EQUIPMENT_FIELD>;
export type ArcFlashInput = v.InferOutput<typeof ARC_FLASH_INPUT_SCHEMA>;

// Engine payload shapes (`crates/heda-core/src/arc_flash.rs`).
export type ArcFlashStatus =
	| {
			kind: 'computed';
			/** cal/cm² at the working distance. */
			incident_energy: number;
			boundary_mm: number;
			/** PEC 2017 Appendix H category; null above 100 cal/cm². */
			category: number | null;
	  }
	| { kind: 'clearing_time_not_set' }
	| { kind: 'no_fault_current' }
	| { kind: 'single_phase' }
	| { kind: 'below_240_v' }
	| { kind: 'outside_range' };

export type ArcFlashRow = {
	id: string;
	name: string;
	equipment: ArcFlashEquipment;
	working_distance_mm: number;
	voltage: number;
	/** A. */
	bolted_fault_current: number | null;
	/** A. */
	arcing_current: number | null;
	/** s. */
	clearing_time: number | null;
	at: number;
	status: ArcFlashStatus;
	/** PEC 2017 Appendix H minimum PPE rating and clothing, once computed. */
	ppe: string | null;
	service_label: boolean;
	service_fault_current: number | null;
};
