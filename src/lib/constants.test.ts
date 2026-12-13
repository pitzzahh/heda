import { describe, expect, it } from 'vitest';
import {
	default_load_types,
	load_type_to_quantity_label,
	load_type_to_varies_label
} from '#lib/constants.js';

describe('load type varies labels', () => {
	// The engine reads a 3P Equipment varies as volt-amperes (sizing::volt_ampere's
	// COMMON_LOAD_TYPES branch), so the label must not read watts: 10 kW entered as
	// "Unit Wattage" at 0.8 PF sized a 14.4 A load where 18.0 A was needed.
	it('reads 3P equipment in VA, not watts', () => {
		expect(load_type_to_varies_label[default_load_types.THREE_P_EQUIPMENT]).toBe('Unit VA');
	});

	it('keeps heating equipment in wattage', () => {
		expect(load_type_to_varies_label[default_load_types.HEATING_EQUIPMENT]).toBe('Unit Wattage');
	});

	it('carries units on the general-lighting labels', () => {
		expect(load_type_to_varies_label[default_load_types.GENERAL_LIGHTING]).toBe(
			'Unit Load (VA/m²)'
		);
		expect(load_type_to_quantity_label[default_load_types.GENERAL_LIGHTING]).toBe(
			'Floor area (m²)'
		);
	});
});
