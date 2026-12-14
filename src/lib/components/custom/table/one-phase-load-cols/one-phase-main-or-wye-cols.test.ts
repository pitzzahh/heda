import { describe, expect, test } from 'vitest';
import { onePhaseMainOrWyeCols } from './one-phase-main-or-wye-cols.js';
import type { PhaseLoadSchedule } from '#lib/types/schedule.js';

type Column = { accessorKey?: string; columns?: Column[]; footer?: () => unknown };

function conductorSize(node: PhaseLoadSchedule) {
	const columns = onePhaseMainOrWyeCols(node) as Column[];
	return columns
		.flatMap((column) => column.columns ?? [])
		.find((c) => c.accessorKey === 'conductor_size');
}

describe('onePhaseMainOrWyeCols', () => {
	test('composes base columns around the conductor group', () => {
		const columns = onePhaseMainOrWyeCols({} as PhaseLoadSchedule);
		expect(columns[0]).toMatchObject({ accessorKey: 'circuit_number' });
		expect(columns.at(-1)).toMatchObject({ header: 'Actions' });
		expect(columns.some((column) => column.header === 'CONDUCTOR')).toBe(true);
	});

	test("flags an overridden conductor with the engine's warning (PEC 2017 3.10.2.1(H)(1))", () => {
		const warning = 'Conductors in parallel must be 50 mm² or larger (PEC 2017 3.10.2.1(H)(1))';
		const cell = conductorSize({
			conductor_size: 38,
			conductor_warning: warning
		} as PhaseLoadSchedule);
		expect(cell?.footer?.()).toMatchObject({
			props: { trigger_value: '38', tooltip_content: warning }
		});
	});

	test('a missing conductor shows the engine\u2019s reason, not a generic text', () => {
		const reason = 'No conductor carries 900 A on 1 set(s): run more sets in parallel';
		const cell = conductorSize({
			conductor_size: -1,
			conductor_warning: reason
		} as PhaseLoadSchedule);
		expect(cell?.footer?.()).toMatchObject({
			props: { trigger_value: '-', tooltip_content: reason }
		});
	});

	test('shows a conductor note plainly, not as an error', () => {
		const note =
			'The conductors carry 92.4 A, 140 % of the nameplate current (PEC 2017 6.20.2.3(A))';
		const cell = conductorSize({
			conductor_size: 30,
			conductor_note: note
		} as PhaseLoadSchedule);
		expect(cell?.footer?.()).toMatchObject({
			props: { trigger_value: '30', tooltip_content: note, tone: 'note' }
		});
	});

	test('shows the size as it is without a warning', () => {
		const cell = conductorSize({ conductor_size: 50 } as PhaseLoadSchedule);
		expect(cell?.footer?.()).toBe(50);
	});
});
