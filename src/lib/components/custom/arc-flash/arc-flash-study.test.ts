import { describe, expect, it } from 'vitest';
import { summary } from './arc-flash-study.svelte';
import type { ArcFlashRow } from '#lib/types/arc-flash.js';

const row = (status: ArcFlashRow['status']): ArcFlashRow => ({
	id: 'MDP',
	name: 'MDP',
	equipment: 'panel',
	working_distance_mm: 455,
	voltage: 400,
	bolted_fault_current: 28302,
	arcing_current: 13492,
	clearing_time: null,
	at: 1600,
	status,
	ppe: null,
	service_label: false,
	service_fault_current: null
});

describe('summary', () => {
	it('gives the energy, boundary and category, or says why there is none', () => {
		expect(
			summary(row({ kind: 'computed', incident_energy: 2.314, boundary_mm: 680.4, category: 1 }))
		).toBe('2.31 cal/cm² at 455 mm · boundary 680 mm · category 1');
		expect(summary(row({ kind: 'clearing_time_not_set' }))).toBe('Clearing time not set');
		expect(
			summary(row({ kind: 'computed', incident_energy: 120, boundary_mm: 9000, category: null }))
		).toContain('category none (above 100 cal/cm²)');
	});
});
