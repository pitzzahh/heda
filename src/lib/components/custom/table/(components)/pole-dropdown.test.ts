// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

vi.mock('#lib/db/mutations/index.js', () => ({ changePole: vi.fn() }));
vi.mock('svelte-sonner', () => ({ toast: { success: vi.fn() } }));

import PoleDropdown from './pole-dropdown.svelte';
import type { PhaseLoadSchedule } from '#lib/types/schedule.js';

afterEach(() => {
	document.body.innerHTML = '';
});

function offered(min_poles: number) {
	const node = { id: 'n', min_poles } as PhaseLoadSchedule;
	const component = mount(PoleDropdown, {
		target: document.body,
		props: { node, current_pole: '3' }
	});
	document
		.querySelector('[data-slot="select-trigger"]')
		?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
	flushSync();
	const poles = [...document.querySelectorAll('[data-slot="select-item"]')].map((item) =>
		item.textContent?.trim()
	);
	unmount(component);
	return poles;
}

describe('PoleDropdown', () => {
	// PEC 2017 2.40.1.15: a pole on each ungrounded conductor.
	test('offers no fewer poles than the circuit has ungrounded conductors', () => {
		expect(offered(1)).toEqual(['1', '2', '3']);
		expect(offered(2)).toEqual(['2', '3']);
		expect(offered(3)).toEqual(['3']);
	});
});
