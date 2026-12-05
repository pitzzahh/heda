// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

const { addNode, toast_error } = vi.hoisted(() => ({
	addNode: vi.fn(),
	toast_error: vi.fn()
}));

vi.mock('#lib/db/mutations/index.js', () => ({
	addNode,
	updateNode: vi.fn()
}));

vi.mock('#lib/db/queries/index.js', () => ({
	checkNodeExists: () => false
}));

vi.mock('svelte-sonner', () => ({
	toast: { warning: vi.fn(), info: vi.fn(), success: vi.fn(), error: toast_error }
}));

vi.stubGlobal(
	'ResizeObserver',
	class {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
);

import { default_phases } from '#lib/constants.js';
import type { Node } from '#lib/types/db.js';
import PanelFormFixture from './generic-phase-main-panel-form.fixture.svelte';
import PanelForm1pFixture from './generic-phase-main-panel-form-1p.fixture.svelte';

afterEach(() => {
	document.body.innerHTML = '';
	vi.clearAllMocks();
});

function disabled_trigger() {
	return document.querySelector('button[disabled]');
}

describe('GenericPhaseMainPanelForm', () => {
	test('renders every section through the extracted field components', () => {
		const component = mount(PanelFormFixture, { target: document.body });
		flushSync();
		const text = document.body.textContent ?? '';
		for (const label of [
			'Name',
			'Circuit number',
			'Terminal Temperature',
			'Phase',
			'Ambient Temperature',
			'Length'
		]) {
			expect(text).toContain(label);
		}
		expect(disabled_trigger()).toBeNull();
		unmount(component);
	});

	test('a 3P-Y supply offers 1P and 3P-Y panels without the old type picker', () => {
		const component = mount(PanelFormFixture, { target: document.body });
		flushSync();
		// The phase already says wye, so the WYE/DELTA/ALGO type picker is gone.
		expect(document.body.textContent).not.toContain('Select a panel phase type');
		const trigger = document.querySelector<HTMLButtonElement>('button[role="combobox"]');
		expect(trigger?.disabled).toBe(false);
		unmount(component);
	});

	test('a 1P supply hides the type field and locks the phase trigger', () => {
		const component = mount(PanelForm1pFixture, { target: document.body });
		flushSync();
		const text = document.body.textContent ?? '';
		expect(text).toContain('Phase');
		expect(text).not.toContain('Select a panel phase type');
		expect(disabled_trigger()?.textContent).toContain('1P');
		unmount(component);
	});

	test('invalid submit reaches no mutation', async () => {
		const component = mount(PanelFormFixture, { target: document.body });
		flushSync();
		document
			.querySelector('form')
			?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
		await new Promise((resolve) => setTimeout(resolve, 0));
		flushSync();
		expect(toast_error).toHaveBeenCalledWith('Form is invalid');
		expect(addNode).not.toHaveBeenCalled();
		unmount(component);
	});
	test('editing a panel saves a new supply alone', () => {
		const node_to_edit = {
			id: 'panel-2',
			parent_id: 'panel-0',
			circuit_number: 2,
			length: 10,
			panel_data: { name: 'LP-2', phase: default_phases.THREE_PHASE_WYE }
		} as unknown as Node;
		const save = () =>
			[...document.querySelectorAll<HTMLButtonElement>('button')].find((button) =>
				button.textContent?.trim().startsWith('Save')
			);
		const same = mount(PanelFormFixture, {
			target: document.body,
			props: { action: 'edit', node_to_edit, selected_parent_id: 'panel-0' }
		});
		flushSync();
		expect(save()?.disabled).toBe(true);
		unmount(same);
		document.body.innerHTML = '';
		// The supply is not a form field: picking another one must count as a change.
		const moved = mount(PanelFormFixture, {
			target: document.body,
			props: { action: 'edit', node_to_edit, selected_parent_id: 'panel-1' }
		});
		flushSync();
		expect(save()?.disabled).toBe(false);
		unmount(moved);
	});
});
