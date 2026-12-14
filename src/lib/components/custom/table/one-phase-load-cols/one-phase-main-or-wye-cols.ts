import type { ColumnDef } from '#lib/types/table.js';
import { createLeftMostBaseColumns, createRightMostBaseColumns } from '../base-columns.js';
import type { PhaseLoadSchedule } from '#lib/types/schedule.js';
import { renderComponent } from '@tanstack/svelte-table';
import { ConductorSetsCell, InsulationsDropdown, ErrorCell } from '../(components)/index.js';

export function onePhaseMainOrWyeCols(
	current_node: PhaseLoadSchedule,
	overload = false
): ColumnDef<PhaseLoadSchedule>[] {
	return [
		...createLeftMostBaseColumns<PhaseLoadSchedule>(current_node),
		{
			header: 'CONDUCTOR',
			columns: [
				{
					accessorKey: 'conductor_sets',
					header: () => 'Sets',
					cell: (info) => {
						return renderComponent(ConductorSetsCell, {
							sets: info.row.original.conductor_sets as number,
							node: info.row.original
						});
					},
					footer: () => {
						return renderComponent(ConductorSetsCell, {
							sets: current_node.conductor_sets as number,
							node: current_node
						});
					}
				},
				{
					accessorKey: 'conductor_qty',
					header: () => 'Qty',
					cell: (info) => info.getValue(),
					footer: () => current_node.conductor_qty
				},
				{
					accessorKey: 'conductor_size',
					header: () => 'Size (mm²)',
					cell: (info) => {
						const data = info.row.original;
						if (data.conductor_size === -1) {
							return renderComponent(ErrorCell, {
								trigger_value: '-',
								tooltip_content:
									data.conductor_warning ??
									'No conductor in PEC 2017 Table 3.10.2.6(B)(16) meets this circuit at its ambient and insulation: add conductor sets or change the insulation'
							});
						}
						return conductorWarning(data) ?? info.getValue();
					},
					footer: () => {
						if (current_node.conductor_size === -1) {
							return renderComponent(ErrorCell, {
								trigger_value: '-',
								tooltip_content:
									current_node.conductor_warning ??
									'No conductor in PEC 2017 Table 3.10.2.6(B)(16) meets this circuit at its ambient and insulation: add conductor sets or change the insulation'
							});
						}

						return conductorWarning(current_node) ?? current_node.conductor_size;
					}
				},
				{
					accessorKey: 'conductor_insulation',
					header: 'Insulation',
					cell: (info) => {
						const data = info.row.original;
						return renderComponent(InsulationsDropdown, {
							at: data.at,
							type: 'conductor',
							current_insulation: data.conductor_insulation as string,
							node: data
						});
					},
					footer: () =>
						renderComponent(InsulationsDropdown, {
							at: current_node.at,
							type: 'conductor',
							current_insulation: current_node.conductor_insulation as string,
							node: current_node
						})
				}
			]
		},
		...createRightMostBaseColumns<PhaseLoadSchedule>(current_node, overload)
	];
}

/** The engine's flag on a conductor, shown on its size: a warning in red, a note plainly. */
function conductorWarning(row: PhaseLoadSchedule) {
	if (row.conductor_warning) {
		return renderComponent(ErrorCell, {
			trigger_value: String(row.conductor_size),
			tooltip_content: [row.conductor_warning, row.conductor_note].filter(Boolean).join(' ')
		});
	}
	return (
		row.conductor_note &&
		renderComponent(ErrorCell, {
			trigger_value: String(row.conductor_size),
			tooltip_content: row.conductor_note,
			tone: 'note'
		})
	);
}
