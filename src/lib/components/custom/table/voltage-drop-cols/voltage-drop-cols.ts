import type { VoltageDrop } from '#lib/types/voltage-drop.js';
import type { ColumnDef } from '@tanstack/table-core';
import { renderComponent } from '#lib/components/ui/data-table/index.js';
import VdCurrentCell from '../(components)/vd-current-cell.svelte';
import { ActionsColumnDropdown } from '../(components)/index.js';
import { dashIfNone } from '#lib/utils/format.js';

export const voltageDropColumns = <T extends VoltageDrop>(): ColumnDef<T>[] => [
	{
		accessorKey: 'from_node_name',
		cell: (info) => info.getValue(),
		header: () => 'From NODE'
	},
	{
		accessorKey: 'to_node_name',
		cell: (info) => info.getValue(),
		header: () => 'To NODE'
	},
	{
		header: 'CABLE',
		columns: [
			{
				accessorKey: 'conductor_sets',
				header: () => 'Sets',
				cell: (info) => info.getValue()
			},
			{
				accessorKey: 'conductor_qty',
				header: () => 'Qty',
				cell: (info) => info.getValue()
			},
			{
				accessorKey: 'conductor_size',
				header: () => 'Size (mm²)',
				cell: (info) => dashIfNone(info.getValue())
			}
		]
	},
	{
		header: 'Z',
		columns: [
			{
				accessorKey: 'z',
				cell: (info) => dashIfNone(info.getValue()),
				header: () => '(Ω/305m)'
			}
		]
	},
	{
		header: 'LENGTH',
		columns: [
			{
				accessorKey: 'length',
				cell: (info) => info.getValue(),
				header: '(m)'
			}
		]
	},
	{
		header: 'CURRENT',
		columns: [
			{
				accessorKey: 'current',
				cell: (info) => {
					const current = info.getValue();
					const node = info.row.original;

					return renderComponent(VdCurrentCell, {
						current,
						is_at_used: node.is_at_used_as_currents_value as boolean,
						node
					});
				},
				header: '(A)'
			}
		]
	},
	{
		header: 'Actual Z',
		columns: [
			{
				accessorKey: 'actual_z',
				cell: (info) => dashIfNone(info.getValue()),
				header: () => '(Ω)'
			}
		]
	},
	{
		header: 'VOLTAGE DROP (V)',
		columns: [
			{
				accessorKey: 'voltage_per_segment',
				cell: (info) => dashIfNone(info.getValue()),
				header: () => 'Per Segment'
			},
			{
				accessorKey: 'voltage_at_end_circuit',
				cell: (info) => dashIfNone(info.getValue()),
				header: () => 'At End Circuit'
			}
		]
	},
	{
		header: 'VOLTAGE AT RECEIVING END (V)',
		accessorKey: 'voltage_at_receiving_end',
		cell: (info) => dashIfNone(info.getValue())
	},
	{
		header: 'PERCENT VOLTAGE DROP (%)',
		accessorKey: 'percent_voltage_drop',
		cell: (info) => dashIfNone(info.getValue())
	},
	{
		// 2.10.2.2(A) FPN No. 4, 2.15.1.2(A)(1) FPN No. 2: recommendations, shown as notes.
		header: 'NOTES',
		accessorKey: 'notes',
		cell: (info) => info.getValue<string[] | undefined>()?.join('; ') ?? ''
	},

	{
		header: 'Actions',
		cell: ({ row }) => {
			return renderComponent(ActionsColumnDropdown, {
				node: row.original,
				is_in_vd_table: true
			});
		}
	}
];
