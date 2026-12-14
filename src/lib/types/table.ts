import type { CellData, ColumnDef as TanstackColumnDef, RowData } from '@tanstack/svelte-table';
import type { TABLE_FEATURES } from '#lib/components/custom/table/features.js';

/** A column of heda's tables, bound to their feature set. */
export type ColumnDef<
	TData extends RowData,
	TValue extends CellData = CellData
> = TanstackColumnDef<typeof TABLE_FEATURES, TData, TValue>;
