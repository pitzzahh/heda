// @vitest-environment jsdom
import { flushSync, mount, tick, unmount } from 'svelte';
import { afterAll, afterEach, beforeAll, expect, test, vi } from 'vitest';
import Fixture from './virtual-card-list.fixture.svelte';

const COUNT = 100;
const VIEWPORT_HEIGHT = 600;
const ITEM_HEIGHT = 240;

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
	// jsdom has no layout: the list's scroll box reports a viewport, items a fixed height.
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

function render(count: number) {
	const target = document.body.appendChild(document.createElement('div'));
	app = mount(Fixture, { target, props: { count } });
	flushSync();
	return target;
}

async function settle() {
	await tick();
	flushSync();
}

const cards = () => [...document.querySelectorAll('section')].map((card) => card.textContent);

test('renders the intro and a window of cards, and follows the scroll', async () => {
	const target = render(COUNT);
	await settle();

	expect(document.body.textContent).toContain('Intro');
	const first = cards();
	expect(first[0]).toBe('Card 0');
	expect(first.length).toBeGreaterThan(0);
	expect(first.length).toBeLessThan(COUNT);

	const scroll = target.querySelector<HTMLDivElement>('div.overflow-y-auto')!;
	scroll.scrollTop = (COUNT + 1) * ITEM_HEIGHT - VIEWPORT_HEIGHT;
	scroll.dispatchEvent(new Event('scroll'));
	await settle();

	const last = cards();
	expect(last.length).toBeLessThan(COUNT);
	expect(last.at(-1)).toBe(`Card ${COUNT - 1}`);
	expect(document.body.textContent).not.toContain('Intro');
});

test('shows the intro and the empty state when there are no cards', async () => {
	render(0);
	await settle();
	expect(cards()).toEqual([]);
	expect(document.body.textContent).toContain('Intro');
	expect(document.body.textContent).toContain('Nothing');
});
