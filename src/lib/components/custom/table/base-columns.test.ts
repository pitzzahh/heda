import type { ColumnDef } from '#lib/types/table.js';
import { describe, expect, test } from 'vitest';
import { createLeftMostBaseColumns, createRightMostBaseColumns } from './base-columns.js';
import type { PhaseLoadSchedule } from '#lib/types/schedule.js';

const stub = {} as PhaseLoadSchedule;

function keysOf(columns: ColumnDef<PhaseLoadSchedule>[]): unknown[] {
	return columns.map((column) => ('accessorKey' in column ? column.accessorKey : undefined));
}

function subcolumnsOf(column: ColumnDef<PhaseLoadSchedule> | undefined): unknown[] {
	if (!column || !('columns' in column) || !column.columns) return [];
	return keysOf(column.columns as ColumnDef<PhaseLoadSchedule>[]);
}

describe('schedule base columns', () => {
	test('left columns open with circuit, description and power', () => {
		const columns = createLeftMostBaseColumns(stub);
		expect(keysOf(columns).slice(0, 5)).toEqual([
			'circuit_number',
			'load_description',
			'voltage',
			'va',
			'current'
		]);
		const breaker = columns.find((column) => column.header === 'CIRCUIT BREAKER');
		expect(subcolumnsOf(breaker)).toEqual(['at', 'ampere_frames', 'pole', 'kaic']);
	});

	test('right columns close with grounding, conduit and actions', () => {
		const columns = createRightMostBaseColumns(stub);
		const headers = columns.map((column) =>
			typeof column.header === 'string' ? column.header : undefined
		);
		expect(headers).toEqual(['EGC', 'CONDUIT', 'Actions']);
	});

	test('a schedule with a nameplate motor adds its overload relay column (PEC 2017 4.30.3.2(A)(1))', () => {
		const columns = createRightMostBaseColumns(stub, true);
		expect(columns.map((column) => column.header).slice(-2)).toEqual(['OVERLOAD (A)', 'Actions']);
		expect(keysOf(columns)).toContain('overload');
	});

	test("the VA cell shows the engine's load warning (PEC 2017 Table 2.20.2.3)", () => {
		const warning = 'PEC 2017 Table 2.20.2.3 sets at least 28 VA/m² for Office buildings';
		const va = createLeftMostBaseColumns(stub).find(
			(column) => 'accessorKey' in column && column.accessorKey === 'va'
		) as unknown as { cell: (info: unknown) => unknown };
		const info = (load_warning?: string) => ({
			getValue: () => 1000,
			row: { original: { load_warning } }
		});
		expect(va.cell(info())).toBe(1000);
		expect(va.cell(info(warning))).toMatchObject({
			props: { trigger_value: '1000', tooltip_content: warning }
		});
	});

	test("the AT cell shows the engine's breaker note plainly, not as an error", () => {
		const note = 'PEC 2017 2.40.7.8: this breaker is 1200 A or more';
		const breaker = createLeftMostBaseColumns(stub).find(
			(column) => column.header === 'CIRCUIT BREAKER'
		) as unknown as { columns: { cell: (info: unknown) => unknown }[] };
		const at = breaker.columns[0];
		const info = (breaker_note?: string) => ({
			getValue: () => 1600,
			row: { original: { breaker_note } }
		});
		expect(at.cell(info(note))).toMatchObject({
			props: { trigger_value: '1600', tooltip_content: note, tone: 'note' }
		});
		expect(at.cell(info())).toBe(1600);
	});

	test('a breaker note in the AT footer still runs the child-breaker check', () => {
		const note = 'This main feeds a fire pump (PEC 2017 6.95.1.4(B)(2)(a)(1))';
		const columns = createLeftMostBaseColumns({
			at: 60,
			breaker_note: note
		} as PhaseLoadSchedule);
		const breaker = columns.find((column) => column.header === 'CIRCUIT BREAKER') as unknown as {
			columns: { footer: (props: unknown) => unknown }[];
		};
		const props = {
			table: {
				getFilteredRowModel: () => ({ rows: [{ original: { at: 80 } }] })
			}
		};
		expect(breaker.columns[0].footer(props)).toMatchObject({
			props: { at: '60', has_greater_child_at: true, note }
		});
	});

	test("the AT footer shows the engine's breaker warning (PEC 2017 2.10.2.1)", () => {
		const warning = 'A branch circuit with two or more outlets is 50 A at most (PEC 2017 2.10.2.1)';
		const columns = createLeftMostBaseColumns({
			at: 0,
			breaker_warning: warning
		} as PhaseLoadSchedule);
		const breaker = columns.find((column) => column.header === 'CIRCUIT BREAKER') as unknown as {
			columns: { footer: () => unknown }[];
		};
		expect(breaker.columns[0].footer()).toMatchObject({
			props: { trigger_value: '-', tooltip_content: warning }
		});
	});
});
