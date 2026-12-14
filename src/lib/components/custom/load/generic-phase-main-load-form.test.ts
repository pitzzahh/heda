// @vitest-environment jsdom
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterEach, describe, expect, test, vi } from 'vitest';

const { addNode, updateNode, toast_error } = vi.hoisted(() => ({
	addNode: vi.fn(),
	updateNode: vi.fn(async () => ({})),
	toast_error: vi.fn()
}));

vi.mock('$app/state', () => ({
	page: { params: { id: 'schedule_panel-1' } }
}));

vi.mock('#lib/db/mutations/index.js', () => ({
	addNode,
	updateNode
}));

vi.mock('#lib/db/queries/index.js', () => ({
	checkNodeExists: () => false,
	getNode: () => undefined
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

vi.stubGlobal('requestAnimationFrame', (callback: () => void) => setTimeout(callback, 0));

Object.defineProperty(Element.prototype, 'animate', {
	value: () => ({ onfinish: null, cancel: () => {}, finished: Promise.resolve() }),
	configurable: true
});

import { DEFAULT_LOADS } from '#lib/constants.js';
import LoadFormFixture from './generic-phase-main-load-form.fixture.svelte';
import LoadFormEditFixture from './generic-phase-main-load-form-edit.fixture.svelte';
import { synchronousPfApplies, withoutStaleNameplate } from './generic-phase-main-load-form.svelte';

const MOTOR_EQUIPMENT = ['hermetic_compressor', 'elevator', 'fire_pump'];

afterEach(() => {
	document.body.innerHTML = '';
	vi.clearAllMocks();
});

function click_button(label: string) {
	const button = [...document.querySelectorAll('button')].find((element) =>
		element.textContent?.includes(label)
	);
	button?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
	flushSync();
}

describe('GenericPhaseMainLoadForm', () => {
	test('renders every section through the extracted field components', () => {
		const component = mount(LoadFormFixture, { target: document.body });
		flushSync();
		const text = document.body.textContent ?? '';
		expect(text).toContain('Circuit number');
		expect(text).toContain('Ambient Temperature');
		expect(text).toContain('Length');

		click_button('Custom');
		const custom_text = document.body.textContent ?? '';
		expect(custom_text).toContain('Load description');
		expect(custom_text).toContain('Varies');
		expect(custom_text).toContain('Continuous');
		expect(custom_text).toContain('Load type');
		unmount(component);
	});

	test('selecting a default load fills the dependent inputs', async () => {
		const component = mount(LoadFormFixture, { target: document.body });
		flushSync();
		click_button('Default');

		click_button('Select a load description');
		await tick();
		flushSync();
		const first_option = document.querySelector('[role="option"]');
		expect(first_option?.textContent).toContain(DEFAULT_LOADS[0].description);
		first_option?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
		await tick();
		flushSync();

		const selected_trigger = [...document.querySelectorAll('button')].find((element) =>
			element.textContent?.includes(DEFAULT_LOADS[0].description)
		);
		expect(selected_trigger?.textContent).toContain(DEFAULT_LOADS[0].description);
		// The continuous box is the last one, after the rooftop box (3.10.2.6(B)(3)(c)).
		const continuous_box = [...document.querySelectorAll('[role="checkbox"]')].at(-1);
		expect(continuous_box?.getAttribute('aria-checked')).toBe(String(DEFAULT_LOADS[0].continuous));
		unmount(component);
	});

	test('a dwelling preset fills its PEC 2017 2.10.1.11(C) circuit, and duty stays editable', async () => {
		const component = mount(LoadFormFixture, { target: document.body });
		flushSync();
		click_button('Default');
		click_button('Select a load description');
		await tick();
		flushSync();
		const bathroom = [...document.querySelectorAll('[role="option"]')].find((element) =>
			element.textContent?.includes('Bathroom Branch Circuit')
		);
		bathroom?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
		await tick();
		flushSync();

		expect(document.body.textContent).toContain('Bathroom, 2.10.1.11(C)(3)');
		// The continuous box is the last one, after the rooftop box (3.10.2.6(B)(3)(c)).
		const continuous_box = [...document.querySelectorAll('[role="checkbox"]')].at(-1);
		expect(continuous_box?.hasAttribute('disabled')).toBe(false);
		unmount(component);
	});

	test('invalid submit reaches no mutation', async () => {
		const component = mount(LoadFormFixture, { target: document.body });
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

	test('a custom load left not continuous starts as false, not missing', async () => {
		const component = mount(LoadFormFixture, { target: document.body });
		flushSync();
		click_button('Custom');
		document
			.querySelector('form')
			?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
		await new Promise((resolve) => setTimeout(resolve, 0));
		flushSync();
		const label = [...document.querySelectorAll('label')].find(
			(element) => element.textContent?.trim() === 'Continuous'
		);
		// The box shows unticked, so the form must hold false: no error on it.
		expect(label?.classList.contains('text-destructive')).toBe(false);
		expect(label?.parentElement?.querySelector('[role="alert"]')).toBeNull();
		unmount(component);
	});

	test('a load with no continuous key (an upgraded v1 file) still saves', async () => {
		const component = mount(LoadFormEditFixture, { target: document.body });
		flushSync();
		// The Continuous box is hidden on a motor, so nothing can tick it: the form must
		// hold the engine's reading of an absent key (continuous) itself.
		document
			.querySelector('form')
			?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
		await new Promise((resolve) => setTimeout(resolve, 0));
		flushSync();
		expect(toast_error).not.toHaveBeenCalledWith('Form is invalid');
		expect(updateNode).toHaveBeenCalledWith(
			expect.objectContaining({
				load_data: expect.objectContaining({ continuous: true })
			})
		);
		unmount(component);
	});

	test('a load that stops being a motor drops its nameplate (PEC 2017 4.30.3.2(A)(1))', () => {
		const nameplate = { nameplate_current: 31.6, nameplate_marked: true };
		const typed = { ...nameplate, motor_type: 'wound_rotor' };
		const lighting = withoutStaleNameplate(
			{ load_type: 'lighting_load', ...typed },
			MOTOR_EQUIPMENT
		);
		expect(JSON.parse(JSON.stringify(lighting))).toEqual({ load_type: 'lighting_load' });
		const motor = { load_type: 'three_phase_motor_rated_current', ...typed };
		expect(withoutStaleNameplate(motor, MOTOR_EQUIPMENT)).toBe(motor);
		// Wound-rotor and design letters are polyphase types (PEC 2017 Table 4.30.4.2).
		const one_phase = withoutStaleNameplate(
			{ load_type: 'one_phase_motor_rated_current', ...typed },
			MOTOR_EQUIPMENT
		);
		expect(JSON.parse(JSON.stringify(one_phase))).toEqual({
			load_type: 'one_phase_motor_rated_current',
			...nameplate
		});
	});

	test('only general lighting keeps its occupancy (PEC 2017 Table 2.20.2.3)', () => {
		const office = { load_type: 'general_lighting', occupancy: 'offices' };
		expect(withoutStaleNameplate(office, MOTOR_EQUIPMENT)).toEqual(office);
		const outlet = withoutStaleNameplate(
			{ load_type: 'convenience_outlet', occupancy: 'offices' },
			MOTOR_EQUIPMENT
		);
		expect(JSON.parse(JSON.stringify(outlet))).toEqual({ load_type: 'convenience_outlet' });
	});

	test('only a low-speed synchronous motor by horsepower keeps its power factor (PEC 2017 Table 4.30.14.4 fn 1)', () => {
		const synchronous = {
			load_type: 'three_phase_motor_horse_power',
			motor_type: 'low_speed_synchronous',
			synchronous_power_factor: 0.9
		};
		expect(withoutStaleNameplate(synchronous, MOTOR_EQUIPMENT)).toEqual(synchronous);
		const cage = withoutStaleNameplate(
			{ ...synchronous, motor_type: 'squirrel_cage' },
			MOTOR_EQUIPMENT
		);
		expect(cage.synchronous_power_factor).toBeUndefined();
		const rated = withoutStaleNameplate(
			{ ...synchronous, load_type: 'three_phase_motor_rated_current' },
			MOTOR_EQUIPMENT
		);
		expect(rated.synchronous_power_factor).toBeUndefined();
	});

	test('a synchronous power factor applies only on delta inside the table (PEC 2017 Table 4.30.14.4 fn 1)', () => {
		const factors = [
			{
				value: 0.8,
				label: '80%',
				flc_230: [
					['25', 66.25],
					['200', 531.25]
				] as const
			}
		];
		expect(synchronousPfApplies('three_phase_delta', '25', factors)).toBe(true);
		expect(synchronousPfApplies('three_phase_wye', '25', factors)).toBe(false);
		expect(synchronousPfApplies('three_phase_delta', '10', factors)).toBe(false);
		expect(synchronousPfApplies('three_phase_delta', undefined, factors)).toBe(false);
	});

	test('fixed space heating is stored continuous whatever the box said (PEC 2017 4.24.1.3(B))', () => {
		const heating = withoutStaleNameplate(
			{ load_type: 'heating_equipment', continuous: false },
			MOTOR_EQUIPMENT
		);
		expect(heating.continuous).toBe(true);
		const lighting = withoutStaleNameplate(
			{ load_type: 'lighting_load', continuous: false },
			MOTOR_EQUIPMENT
		);
		expect(lighting.continuous).toBe(false);
	});

	test('equipment never stays on general lighting, where its field is hidden', () => {
		const stale = withoutStaleNameplate(
			{ load_type: 'general_lighting', equipment: 'welder' },
			MOTOR_EQUIPMENT
		);
		expect(JSON.parse(JSON.stringify(stale))).toEqual({ load_type: 'general_lighting' });
	});

	test('equipment stays only on a load of its kind, motor or not', () => {
		const compressor = {
			load_type: 'three_phase_motor_rated_current',
			equipment: 'hermetic_compressor'
		};
		expect(withoutStaleNameplate(compressor, MOTOR_EQUIPMENT)).toBe(compressor);
		const welder = { load_type: 'heating_equipment', equipment: 'welder' };
		// Heating is stored continuous (4.24.1.3(B)); its equipment stays.
		expect(withoutStaleNameplate(welder, MOTOR_EQUIPMENT)).toEqual({
			...welder,
			continuous: true
		});
		const stale = withoutStaleNameplate(
			{ load_type: 'three_phase_equipment', equipment: 'hermetic_compressor' },
			MOTOR_EQUIPMENT
		);
		expect(JSON.parse(JSON.stringify(stale))).toEqual({ load_type: 'three_phase_equipment' });
	});
});
