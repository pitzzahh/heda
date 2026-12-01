import type { ColumnDef } from '@tanstack/table-core';
import { describe, expect, test } from 'vitest';
import { voltageDropColumns } from './voltage-drop-cols.js';
import type { VoltageDrop } from '#lib/types/voltage-drop.js';

function keysOf(columns: ColumnDef<VoltageDrop>[]): unknown[] {
	return columns.map((column) => ('accessorKey' in column ? column.accessorKey : undefined));
}

describe('voltageDropColumns', () => {
	test('spans from/to nodes through cable to results', () => {
		const columns = voltageDropColumns<VoltageDrop>();
		expect(keysOf(columns).slice(0, 2)).toEqual(['from_node_name', 'to_node_name']);
		const headers = columns.map((column) => column.header).filter((h) => typeof h === 'string');
		expect(headers).toContain('CABLE');
	});

	test('shows the 3 % / 5 % FPN notes as text', () => {
		const notes = voltageDropColumns<VoltageDrop>().find(
			(column) => 'accessorKey' in column && column.accessorKey === 'notes'
		);
		const cell = notes?.cell as (info: { getValue: () => unknown }) => unknown;
		expect(cell({ getValue: () => ['Feeder drop over 3 %', 'Total drop over 5 %'] })).toBe(
			'Feeder drop over 3 %; Total drop over 5 %'
		);
		expect(cell({ getValue: () => undefined })).toBe('');
	});
});
