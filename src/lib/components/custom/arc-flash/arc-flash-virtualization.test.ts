// @vitest-environment jsdom
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterAll, afterEach, beforeAll, expect, test, vi } from 'vitest';
import type { ArcFlashRow } from '#lib/types/arc-flash.js';

const ROW_COUNT = 100;
const VIEWPORT_HEIGHT = 600;
const ITEM_HEIGHT = 240;

vi.mock('svelte-sonner', () => ({ toast: { error: vi.fn(), success: vi.fn() } }));
vi.mock('#lib/db/queries/index.js', () => ({
	getNode: () => undefined,
	getSnapshotRevision: () => 0,
	getArcFlashAsync: () =>
		Promise.resolve(
			Array.from({ length: ROW_COUNT }, (_, index): ArcFlashRow => ({
				id: `panel-${index}`,
				name: `Panel ${index}`,
				equipment: 'panel',
				working_distance_mm: 455,
				voltage: 400,
				bolted_fault_current: null,
				arcing_current: null,
				clearing_time: null,
				at: 100,
				status: { kind: 'clearing_time_not_set' },
				ppe: null,
				service_label: false,
				service_fault_current: null
			}))
		)
}));

import ArcFlashStudy from './arc-flash-study.svelte';

class FakeResizeObserver {
	observe() {}
	unobserve() {}
	disconnect() {}
}
vi.stubGlobal('ResizeObserver', FakeResizeObserver);

const descriptors = {
	clientHeight: Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight'),
	offsetHeight: Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight')
};

beforeAll(() => {
	// jsdom has no layout: the study's scroll box reports a viewport, items a fixed height.
	Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
		configurable: true,
		get() {
			return this.classList?.contains('overflow-y-auto') ? VIEWPORT_HEIGHT : 0;
		}
	});
	Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
		configurable: true,
		get() {
			return this.hasAttribute?.('data-index') ? ITEM_HEIGHT : 0;
		}
	});
});

afterAll(() => {
	for (const [key, descriptor] of Object.entries(descriptors)) {
		if (descriptor) Object.defineProperty(HTMLElement.prototype, key, descriptor);
	}
});

let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
	if (app) unmount(app);
	app = undefined;
	document.body.innerHTML = '';
});

async function settle() {
	await tick();
	await Promise.resolve();
	await tick();
	flushSync();
}

const cardNames = () => [...document.querySelectorAll('section h3')].map((h) => h.textContent);

test('renders a window of panel cards and follows the scroll', async () => {
	const target = document.body.appendChild(document.createElement('div'));
	app = mount(ArcFlashStudy, { target });
	await settle();

	const first = cardNames();
	expect(document.body.textContent).toContain('PEC 2017 1.3.2.1(F)(6)');
	expect(first.length).toBeGreaterThan(0);
	expect(first.length).toBeLessThan(ROW_COUNT);
	expect(first[0]).toContain('Panel 0');

	const scroll = target.querySelector<HTMLDivElement>('div.overflow-y-auto')!;
	scroll.scrollTop = (ROW_COUNT + 1) * ITEM_HEIGHT - VIEWPORT_HEIGHT;
	scroll.dispatchEvent(new Event('scroll'));
	await settle();

	const last = cardNames();
	expect(last.length).toBeLessThan(ROW_COUNT);
	expect(last.at(-1)).toContain(`Panel ${ROW_COUNT - 1}`);
	expect(document.body.textContent).not.toContain('PEC 2017 1.3.2.1(F)(6)');
});
