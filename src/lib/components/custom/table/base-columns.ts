import { renderComponent } from '@tanstack/svelte-table';
import type { ColumnDef } from '#lib/types/table.js';
import type { PhaseLoadSchedule } from '#lib/types/schedule.js';
import {
	PoleDropdown,
	LoadDescriptionCell,
	ErrorCell,
	AtFooterCell,
	InsulationsDropdown,
	ActionsColumnDropdown,
	KaicCell
} from './(components)/index.js';

export const createLeftMostBaseColumns = <T extends PhaseLoadSchedule>(
	current_node: PhaseLoadSchedule
): ColumnDef<T>[] => [
	{
		accessorKey: 'circuit_number',
		header: () => 'CRKT #',
		footer: () => 'Total'
	},
	{
		accessorKey: 'load_description',
		header: 'LOAD DESCRIPTION',
		cell: (info) => {
			const data = info.row.original;

			if (data.load_data && data.load_data.config_preference === 'DEFAULT') {
				return info.getValue();
			}

			return renderComponent(LoadDescriptionCell, {
				load_description: data.load_description,
				node_id: data.id,
				node_type: data.node_type as 'panel' | 'load'
			});
		},
		footer: () => 'MAIN'
	},
	{
		accessorKey: 'voltage',
		header: 'VOLTAGE (V)',
		// The panel's own voltage: on a 3P-Y panel its rows mix 230 V and 400 V circuits (delta: all 230 V).
		footer: () => current_node.voltage
	},
	{
		accessorKey: 'va',
		header: 'APPARENT POWER (VA)',
		cell: (info) => {
			const { load_warning } = info.row.original;
			if (!load_warning) return info.getValue();
			return renderComponent(ErrorCell, {
				trigger_value: String(info.getValue()),
				tooltip_content: load_warning
			});
		},
		footer: () => {
			return current_node.va;
		}
	},
	{
		accessorKey: 'current',
		header: 'CURRENT (A)',
		footer: () => {
			return current_node.current.toFixed(2);
		}
	},

	{
		header: 'CIRCUIT BREAKER',
		columns: [
			{
				accessorKey: 'at',
				cell: (info) => {
					const at = info.getValue();
					const { breaker_warning, breaker_note } = info.row.original;

					if (breaker_warning) {
						return renderComponent(ErrorCell, {
							trigger_value: at ? String(at) : '-',
							tooltip_content: [breaker_warning, breaker_note].filter(Boolean).join(' ')
						});
					}

					if (breaker_note) {
						return renderComponent(ErrorCell, {
							trigger_value: at ? String(at) : '-',
							tooltip_content: breaker_note,
							tone: 'note'
						});
					}

					if (!at) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid AT found for the given current.'
						});
					}

					return at;
				},
				header: () => 'AT',
				footer: (props) => {
					if (current_node.breaker_warning) {
						return renderComponent(ErrorCell, {
							trigger_value: current_node.at ? String(current_node.at) : '-',
							tooltip_content: [current_node.breaker_warning, current_node.breaker_note]
								.filter(Boolean)
								.join(' ')
						});
					}

					const child_load_ampere_trips = props.table
						.getFilteredRowModel()
						.rows.map((row) => row.original.at || row.original.overrided_at)
						.filter(Boolean);

					const has_greater_child_at = child_load_ampere_trips.some(
						(child_at) => child_at && child_at >= current_node.at
					);

					if (!current_node.at) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid AT found for the given current.'
						});
					}

					return renderComponent(AtFooterCell, {
						at: !current_node.at ? '' : current_node.at.toString(),
						has_greater_child_at,
						note: current_node.breaker_note
					});
				}
			},
			{
				accessorKey: 'ampere_frames',
				cell: (info) => info.getValue(),
				header: () => 'AF',
				footer: () => current_node.ampere_frames
			},
			{
				accessorKey: 'pole',
				cell: (info) => {
					const data = info.row.original;
					return renderComponent(PoleDropdown, {
						current_pole: data.pole as '1' | '2' | '3',
						node: data
					});
				},

				header: () => 'Pole',
				footer: () => {
					return renderComponent(PoleDropdown, {
						current_pole: current_node.pole as '1' | '2' | '3',
						node: current_node
					});
				}
			},
			{
				accessorKey: 'kaic',
				// Unmarked breakers count as 5 kA, as the engine checks them (PEC 2017 1.10.1.9).
				cell: (info) =>
					renderComponent(KaicCell, {
						kaic: Number(info.row.original.kaic) || 5,
						node: info.row.original
					}),
				header: () => 'kAIC',
				footer: () =>
					renderComponent(KaicCell, { kaic: Number(current_node.kaic) || 5, node: current_node })
			}
		]
	}
];

/** `overload`: add the motors' overload relay column (PEC 2017 4.30.3.2(A)(1)). */
export const createRightMostBaseColumns = <T extends PhaseLoadSchedule>(
	current_node: PhaseLoadSchedule,
	overload = false
): ColumnDef<T>[] => [
	{
		header: 'EGC',
		columns: [
			{
				accessorKey: 'egc_size',
				cell: (info) => {
					if (info.getValue() === -1) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid EGC size found for the given AT.'
						});
					}

					return info.getValue();
				},
				header: () => 'SIZE',
				footer: () => {
					if (current_node.egc_size === -1) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid EGC size found for the given AT.'
						});
					}

					return current_node.egc_size;
				}
			},
			{
				accessorKey: 'egc_insulation',
				cell: (info) => {
					const data = info.row.original;
					return renderComponent(InsulationsDropdown, {
						at: data.at,
						type: 'egc',
						current_insulation: data.egc_insulation as string,
						node: data
					});
				},
				header: () => 'INSULATION',
				footer: () =>
					renderComponent(InsulationsDropdown, {
						at: current_node.at,
						type: 'egc',
						current_insulation: current_node.egc_insulation as string,
						node: current_node
					})
			}
		]
	},
	{
		header: 'CONDUIT',
		columns: [
			{
				accessorKey: 'conduit_size',
				cell: (info) => {
					const data = info.row.original;
					if (data.conductor_size === -1 && !data.overrided_conduit_size) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'Insufficient Information'
						});
					}

					if (data.conduit_size === -1 && !data.overrided_conduit_size) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid conduit size found for the given total conductors.'
						});
					}

					return info.getValue();
				},
				header: () => 'SIZE',
				footer: () => {
					if (current_node.conductor_size === -1 && !current_node.overrided_conduit_size) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'Insufficient Information'
						});
					}

					if (current_node.conduit_size === -1 && !current_node.overrided_conduit_size) {
						return renderComponent(ErrorCell, {
							trigger_value: '-',
							tooltip_content: 'No valid conduit size found for the given total conductors.'
						});
					}

					return current_node.conduit_size;
				}
			},
			{
				accessorKey: 'conduit_type',
				cell: (info) => info.getValue(),
				header: () => 'TYPE',
				footer: () => current_node.conduit_type
			}
		]
	},
	...(overload
		? [
				{
					accessorKey: 'overload',
					header: 'OVERLOAD (A)',
					cell: (info) => info.getValue() ?? '',
					footer: () => 'N/A'
				} satisfies ColumnDef<T>
			]
		: []),
	{
		header: 'Actions',
		cell: ({ row }) => {
			return renderComponent(ActionsColumnDropdown, {
				node: row.original
			});
		},

		footer: () => {
			return renderComponent(ActionsColumnDropdown, {
				node: current_node as PhaseLoadSchedule
			});
		}
	}
];
