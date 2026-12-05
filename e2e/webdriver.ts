// A minimal W3C WebDriver client over fetch, for tauri-driver (see e2e/run.ts).

const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';

export type Element = { [ELEMENT]: string };

type Reply<T> = { value: T };

export const DRIVER_URL = `http://127.0.0.1:${process.env.E2E_DRIVER_PORT ?? '4444'}`;

async function command<T>(method: 'GET' | 'POST' | 'DELETE', path: string, body?: object) {
	const response = await fetch(`${DRIVER_URL}${path}`, {
		method,
		headers: { 'Content-Type': 'application/json' },
		body: body ? JSON.stringify(body) : undefined
	});
	const reply = (await response.json()) as Reply<T | { error: string; message: string }>;
	if (!response.ok) {
		const { error, message } = reply.value as { error: string; message: string };
		throw new Error(`WebDriver ${method} ${path}: ${error}: ${message}`);
	}
	return reply.value as T;
}

/** Polls `check` until it answers something truthy, or throws `what` after `timeout` ms. */
export async function waitFor<T>(what: string, check: () => Promise<T> | T, timeout = 15_000) {
	const deadline = Date.now() + timeout;
	let last_error: unknown;
	for (;;) {
		try {
			const value = await check();
			if (value) return value;
		} catch (error) {
			last_error = error;
		}
		if (Date.now() > deadline) {
			const why = last_error instanceof Error ? ` (last error: ${last_error.message})` : '';
			throw new Error(`Timed out waiting for ${what}${why}`);
		}
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
}

// WebKitWebDriver has no `displayed` endpoint: an element shows when it has a box
// and is not hidden.
const VISIBLE = `const e = arguments[0];
	return e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';`;

// WebKitWebDriver scrolls only the page, not the scroll areas inside a dialog.
const SCROLL_INTO_VIEW = "arguments[0].scrollIntoView({ block: 'center' })";

export class Session {
	private constructor(readonly id: string) {}

	/** Launches the app binary with `args` in a new WebDriver session. */
	static async start(application: string, args: string[] = []) {
		const { sessionId } = await command<{ sessionId: string }>('POST', '/session', {
			capabilities: { alwaysMatch: { 'tauri:options': { application, args } } }
		});
		const session = new Session(sessionId);
		// Xvfb has no window manager to size the window: give it a desktop size, so the
		// layout (sidebar open) matches a desktop user's.
		await session.call('POST', '/window/rect', { width: 1440, height: 900 });
		return session;
	}

	private call<T>(method: 'GET' | 'POST' | 'DELETE', path: string, body?: object) {
		return command<T>(method, `/session/${this.id}${path}`, body);
	}

	/** Every element matching the XPath, in document order. */
	findAll(xpath: string, from?: Element) {
		const scope = from ? `/element/${from[ELEMENT]}` : '';
		return this.call<Element[]>('POST', `${scope}/elements`, { using: 'xpath', value: xpath });
	}

	/** Waits for the first displayed element matching the XPath. */
	find(xpath: string, timeout?: number) {
		return waitFor(
			`element ${xpath}`,
			async () => {
				for (const element of await this.findAll(xpath)) {
					if (await this.execute<boolean>(VISIBLE, element)) {
						return element;
					}
				}
			},
			timeout
		);
	}

	/**
	 * Clicks the element, waiting while it is not interactable yet (a menu or dialog
	 * still animating in, an overlay on its way out).
	 */
	async click(target: Element | string) {
		await waitFor(`a clickable ${typeof target === 'string' ? target : 'element'}`, async () => {
			const element = typeof target === 'string' ? await this.find(target) : target;
			await this.execute(SCROLL_INTO_VIEW, element);
			await this.call('POST', `/element/${element[ELEMENT]}/click`, {});
			return true;
		});
	}

	/** Clears the input, then types `text` into it (waiting like `click`). */
	async type(target: Element | string, text: string) {
		await waitFor(`a typable ${typeof target === 'string' ? target : 'element'}`, async () => {
			const element = typeof target === 'string' ? await this.find(target) : target;
			await this.execute(SCROLL_INTO_VIEW, element);
			await this.call('POST', `/element/${element[ELEMENT]}/clear`, {});
			await this.call('POST', `/element/${element[ELEMENT]}/value`, { text });
			return true;
		});
	}

	/**
	 * Selects the input's text and types over it with key events, as a person does.
	 * For inputs that act on focus and blur, which `type`'s W3C clear would trigger.
	 */
	async retype(target: string, text: string) {
		await this.click(target);
		await this.execute('arguments[0].select()', await this.find(target));
		const actions = [...text].flatMap((value) => [
			{ type: 'keyDown', value },
			{ type: 'keyUp', value }
		]);
		await this.call('POST', '/actions', { actions: [{ type: 'key', id: 'keyboard', actions }] });
	}

	/** Runs `script` (a function body; `arguments` holds `args`) in the page. */
	execute<T>(script: string, ...args: unknown[]) {
		return this.call<T>('POST', '/execute/sync', { script, args });
	}

	/** The page as a base64 PNG. */
	screenshot() {
		return this.call<string>('GET', '/screenshot');
	}

	async end() {
		await this.call('DELETE', '');
	}
}
