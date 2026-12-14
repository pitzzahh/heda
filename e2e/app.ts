// Shared helpers for the e2e files: the test registry, the app launcher and the
// few page scripts every flow needs. Environment comes from e2e/run.ts.
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Session, waitFor } from './webdriver.js';

export const ROOT = fileURLToPath(new URL('..', import.meta.url));
export const SAMPLE_PASSWORD = 'heda-sample-2026';

export const tests: { name: string; run: () => Promise<void> }[] = [];

export function test(name: string, run: () => Promise<void>) {
	tests.push({ name, run });
}

/** A throwaway folder for this run's project files. */
export function filesDir() {
	return join(process.env.E2E_HOME ?? '', 'files');
}

/** Copies `samples/<name>.heda` into the run's folder and answers the copy's path. */
export function copySample(name: string, as = name) {
	const path = join(filesDir(), `${as}.heda`);
	copyFileSync(join(ROOT, 'samples', `${name}.heda`), path);
	return path;
}

export function golden<T>(name: string): T {
	return JSON.parse(readFileSync(join(ROOT, 'src/lib/core/golden', `${name}.json`), 'utf8')) as T;
}

export function assertEqual<T>(actual: T, expected: T, what: string) {
	const [a, e] = [JSON.stringify(actual), JSON.stringify(expected)];
	if (a !== e) throw new Error(`${what}: expected ${e}, got ${a}`);
}

export function assert(condition: unknown, what: string): asserts condition {
	if (!condition) throw new Error(what);
}

/**
 * XPath for a `tag` holding a text node that reads `text` (trimmed): its own for
 * any tag, or any of its descendants' for a named one (buttons wrap their label).
 */
export function byText(text: string, tag = '*') {
	const axis = tag === '*' ? 'text()' : './/text()';
	return `//${tag}[${axis}[normalize-space(.)=${xpathString(text)}]]`;
}

export function xpathString(text: string) {
	return text.includes("'") ? `concat('${text.split("'").join(`', "'", '`)}')` : `'${text}'`;
}

let failures = 0;

/**
 * Starts the app (with `args`, e.g. a `.heda` path to open), runs `body`, and always
 * ends the session. A failure keeps a screenshot in the run's folder.
 */
export async function withApp(args: string[], body: (app: App) => Promise<void>) {
	const session = await Session.start(process.env.E2E_APP ?? '', args);
	const app = new App(session);
	try {
		await app.ready();
		await body(app);
		const errors = await app.consoleErrors();
		assertEqual(errors, [], 'console errors');
	} catch (error) {
		const shot = join(process.env.E2E_HOME ?? '', `failure-${++failures}.png`);
		try {
			writeFileSync(shot, Buffer.from(await session.screenshot(), 'base64'));
			console.log(`      screenshot: ${shot}`);
		} catch {
			// The window may already be gone; the error below says why.
		}
		throw error;
	} finally {
		await session.end();
	}
}

export class App {
	constructor(readonly session: Session) {}

	/** Waits for the SvelteKit app, then records console errors from here on. */
	async ready() {
		await waitFor('the app to boot', () =>
			this.session.execute<boolean>(
				"return document.readyState === 'complete' && !!document.querySelector('main, [data-sidebar]')"
			)
		);
		await this.session.execute(HOOK_CONSOLE);
	}

	/** Errors the page logged or threw since `ready()` (or the last reload). */
	consoleErrors() {
		return this.session.execute<string[]>('return window.__e2e_errors ?? []');
	}

	/**
	 * Answers the next native dialogs of the dialog plugin (`save`, `open`, `ask`, …)
	 * with `answers` instead of showing them: WebDriver cannot reach a native window.
	 * Every other IPC call still goes to the real backend.
	 */
	stubDialogs(answers: Record<string, unknown>) {
		return this.session.execute(STUB_DIALOGS, answers);
	}

	/** One engine file (`heda_file`), as bytes. */
	async engineFile(command: string, args: object) {
		const base64 = await this.session.execute<string>(
			`return window.__TAURI_INTERNALS__.invoke('heda_file', { command: arguments[0], args: arguments[1] })
				.then((buffer) => {
					const bytes = new Uint8Array(buffer);
					let text = '';
					for (let i = 0; i < bytes.length; i += 0x8000) {
						text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
					}
					return btoa(text);
				})`,
			command,
			args
		);
		return Buffer.from(base64, 'base64');
	}

	/** Waits until the page shows `text` somewhere visible. */
	waitForText(text: string, timeout?: number) {
		return this.session.find(
			`//*[contains(normalize-space(text()), ${xpathString(text)})]`,
			timeout
		);
	}

	/** The visible text of the page's open toasts. */
	toasts() {
		return this.session.execute<string[]>(
			"return [...document.querySelectorAll('[data-sonner-toast]')].map((t) => t.innerText)"
		);
	}

	/** Waits for a toast whose text includes `text`. */
	waitForToast(text: string) {
		return waitFor(`a toast "${text}"`, async () =>
			(await this.toasts()).find((toast) => toast.includes(text))
		);
	}
}

const HOOK_CONSOLE = `
	if (window.__e2e_errors) return;
	window.__e2e_errors = [];
	const error = console.error.bind(console);
	console.error = (...args) => {
		window.__e2e_errors.push(args.map(String).join(' '));
		error(...args);
	};
	window.addEventListener('error', (e) => window.__e2e_errors.push(String(e.message)));
	window.addEventListener('unhandledrejection', (e) => window.__e2e_errors.push(String(e.reason)));
`;

// Tauri sends IPC through fetch to ipc://localhost/<command> on Linux; only the
// dialog plugin's commands are answered here.
const STUB_DIALOGS = `
	const answers = arguments[0];
	const real = window.__e2e_fetch ?? window.fetch;
	window.__e2e_fetch = real;
	window.fetch = (input, init) => {
		const url = typeof input === 'string' ? input : input.url;
		const match = /^ipc:\\/\\/localhost\\/plugin%3Adialog%7C(\\w+)/.exec(url);
		if (match && match[1] in answers) {
			return Promise.resolve(new Response(JSON.stringify(answers[match[1]]), {
				headers: { 'Tauri-Response': 'ok', 'Content-Type': 'application/json' }
			}));
		}
		return real(input, init);
	};
`;

// Selectors for the app's own controls. They key on labels, roles and data-slot
// attributes, never on styling classes.

/** The input or picker right after the form label `label`. */
export function field(label: string) {
	return `//label[normalize-space(.)=${xpathString(label)}]/following-sibling::*[self::input or self::button][1]`;
}

/** The checkbox under the form label `label`. */
export function checkbox(label: string) {
	return `//label[normalize-space(.)=${xpathString(label)}]/following-sibling::div/button[@role='checkbox']`;
}

export function menuItem(text: string) {
	return byText(text, "*[@role='menuitem']");
}

export function option(text: string) {
	return `//*[@role='option'][normalize-space(.)=${xpathString(text)}]`;
}

/** A button of the open dialog. */
export function dialogButton(text: string) {
	return byText(text, "*[@role='dialog' or @role='alertdialog']//button");
}

/** The "…" actions button of a row in the System Hierarchy tree. */
export function treeActions(name: string) {
	return `//*[@data-sidebar='menu-item'][.//span[normalize-space(.)=${xpathString(name)}]]//*[@data-sidebar='menu-action']`;
}

/** A row of the System Hierarchy tree, to open its schedule. */
export function treeRow(name: string) {
	return `//*[@data-sidebar='menu-item']//span[normalize-space(.)=${xpathString(name)}]`;
}

export const UNDO = "//button[@aria-label='Undo']";
export const REDO = "//button[@aria-label='Redo']";

export type Row = Record<string, string>;

/**
 * The open table's body rows, each cell keyed by its column's header (the last
 * header row; a repeated header keeps its first column).
 */
export function tableRows(app: App) {
	return app.session.execute<Row[]>(`
		const table = [...document.querySelectorAll('table')].find((t) => t.getClientRects().length);
		if (!table) return [];
		const heads = [...table.tHead.rows].at(-1).cells;
		const keys = [...heads].map((cell) => cell.innerText.trim());
		return [...table.tBodies[0].rows].map((row) => {
			const out = {};
			[...row.cells].forEach((cell, i) => {
				if (!(keys[i] in out)) out[keys[i]] = (cell.querySelector('input')?.value ?? cell.innerText).trim();
			});
			return out;
		});
	`);
}

/** The visible table's footer cells, in order. */
export function tableFooter(app: App) {
	return app.session.execute<string[]>(`
		const table = [...document.querySelectorAll('table')].find((t) => t.getClientRects().length);
		return table?.tFoot ? [...table.tFoot.rows].flatMap((r) => [...r.cells].map((c) => c.innerText.trim())) : [];
	`);
}

/** Waits for the row of circuit `circuit` and answers it. */
export function scheduleRow(app: App, circuit: string, check: (row: Row) => boolean = () => true) {
	return waitFor(`schedule row ${circuit}`, async () =>
		(await tableRows(app)).find((row) => row['CRKT #'] === circuit && check(row))
	);
}

/**
 * Creates a project through the home page's form. The save dialog is answered with
 * `<files>/<file>.heda`, made empty first: the backend widens the file scope only for
 * a file that exists or that a real dialog picked.
 */
export async function createProject(app: App, file: string, unit: string, phase: string) {
	const path = join(filesDir(), `${file}.heda`);
	writeFileSync(path, '');
	await app.session.click(byText('New project', 'a'));
	await app.session.type(`//input[@name='["distribution_unit"]']`, unit);
	await app.session.click(`//label[.//text()[normalize-space(.)=${xpathString(phase)}]]`);
	await app.stubDialogs({ save: path });
	await app.session.click(dialogButton('Proceed'));
	await app.waitForText('Phase System');
	return path;
}

/** Adds a panel under `parent` through its tree menu. */
export async function addPanel(
	app: App,
	parent: string,
	name: string,
	phase: string,
	circuit: string
) {
	const s = app.session;
	await s.click(treeActions(parent));
	await s.click(menuItem('Add Panel'));
	await s.type(field('Name'), name);
	await s.click(field('Phase'));
	await s.click(option(phase));
	await s.type(field('Circuit number'), circuit);
	await s.type(field('Length (m)'), '10');
	await s.click(dialogButton('Save'));
	await app.waitForToast(`${name} added`);
}

export type LoadInput = {
	circuit: string;
	description: string;
	type: string;
	quantity: string;
	/** Unit VA, or the horsepower for a motor "by horsepower" type. */
	varies?: string;
	hp?: string;
};

/** Adds a custom load under `panel` through its tree menu. */
export async function addLoad(app: App, panel: string, load: LoadInput) {
	const s = app.session;
	await s.click(treeActions(panel));
	await s.click(menuItem('Add Load'));
	await s.click(dialogButton('Custom'));
	await s.type(field('Circuit number'), load.circuit);
	await s.type(field('Length (m)'), '20');
	await s.type(field('Load description'), load.description);
	await s.type(field('QTY'), load.quantity);
	await s.click(field('Load type'));
	await s.click(option(load.type));
	if (load.varies) await s.type(`//input[@name='["varies"]']`, load.varies);
	if (load.hp) {
		await s.click(field('Horsepower Rating'));
		await s.click(`//*[@role='option'][@data-value=${xpathString(load.hp)}]`);
	}
	// Not continuous. Ticked and unticked: left untouched, the form refuses to save
	// (see the "saves a custom load" test). Motors have no Continuous box (Article 4.30
	// sizes them regardless) and heating's is forced on, so only other loads toggle it.
	if (!load.type.includes('Motor') && !load.type.includes('Heating')) {
		await s.click(checkbox('Continuous'));
		await s.click(checkbox('Continuous'));
	}
	await s.click(dialogButton('Save'));
	await app.waitForToast(`${load.description} added`);
}

/** Whether the first element matching the XPath is disabled. */
export function isDisabled(app: App, xpath: string) {
	return app.session.execute<boolean>(
		'return document.evaluate(arguments[0], document, null, 9).singleNodeValue.disabled',
		xpath
	);
}

const CLOSED_CARET = "//*[@data-sidebar='menu-item']//*[name()='svg'][@data-state='closed']";

/** Opens `unit`'s schedule from the tree, opening tree levels until it shows. */
export async function openSchedule(app: App, unit: string) {
	await waitFor(`${unit} in the tree`, async () => {
		if ((await app.session.findAll(treeRow(unit))).length) return true;
		for (const caret of await app.session.findAll(CLOSED_CARET)) await app.session.click(caret);
	});
	await app.session.click(treeRow(unit));
}

/** Answers the open file's password prompt and waits for the project. */
export async function unlock(app: App, password = SAMPLE_PASSWORD, timeout?: number) {
	await app.session.type("//*[@role='dialog']//input[@type='password']", password);
	await app.session.click(dialogButton('Unlock file'));
	await waitFor(
		'the project to load',
		() => app.waitForToast('Project loaded successfully'),
		timeout
	);
}

// Loads the tree flows add: a lighting load, a 1P motor by hp and a 3P motor by hp.
export const LIGHTS: LoadInput = {
	circuit: '1',
	description: 'Lights',
	type: 'Lighting Load',
	quantity: '10',
	varies: '100'
};
export const PUMP: LoadInput = {
	circuit: '2',
	description: 'Pump',
	type: '1P Motor - Rated Horse Power',
	quantity: '1',
	hp: '1'
};
export const FAN: LoadInput = {
	circuit: '3',
	description: 'Fan',
	type: '3P Motor - Rated Horse Power',
	quantity: '1',
	hp: '5'
};
