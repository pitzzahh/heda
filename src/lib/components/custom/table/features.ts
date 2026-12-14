import { tableFeatures } from '@tanstack/svelte-table';

/** heda's tables only list rows: no sorting, selection, visibility or other optional features. */
export const TABLE_FEATURES = tableFeatures({});
