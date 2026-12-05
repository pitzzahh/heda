// Flows 6-7: saving to the opened file and reopening it in a fresh app, for a
// password file (v2) and a device-key file (v3), and a webview reload that finds
// the engine's session again.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { decryptFilePayload } from '#lib/helpers/file/format.js';
import {
	addPanel,
	assert,
	assertEqual,
	byText,
	copySample,
	createProject,
	openSchedule,
	SAMPLE_PASSWORD,
	scheduleRow,
	tableRows,
	test,
	unlock,
	treeRow,
	type App,
	withApp
} from './app.js';
import { waitFor } from './webdriver.js';

type Saved = { nodes: { panel_data?: { name: string } }[] };

const ROOT_UNIT = 'Apartment Unit (Typical)';

test('a password file saves in place as v2 and reopens with the edit', async () => {
	const path = copySample('sunrise-apartment-7a', 'save-v2');
	await withApp([path], async (app) => {
		await unlock(app);
		await app.session.click(treeRow(ROOT_UNIT));
		await scheduleRow(app, '1', (row) => row['LOAD DESCRIPTION'] === 'Unit Distribution Board');
		await rename(app, '1', 'Unit DB 7A');
		await save(app);
	});
	const raw = readFileSync(path, 'utf8');
	const envelope = JSON.parse(raw) as { v: number; salt: string; payload: string };
	assertEqual(
		[envelope.v, typeof envelope.salt, typeof envelope.payload],
		[2, 'string', 'string'],
		'v2 envelope'
	);
	assert(!raw.includes('Unit DB 7A'), 'the file is not plaintext');
	const saved = await decryptFilePayload<Saved>(raw, SAMPLE_PASSWORD);
	assert(
		saved.nodes.some((node) => node.panel_data?.name === 'Unit DB 7A'),
		'the file has the edit'
	);
	await withApp([path], async (app) => {
		await unlock(app);
		await app.session.click(treeRow(ROOT_UNIT));
		await scheduleRow(app, '1', (row) => row['LOAD DESCRIPTION'] === 'Unit DB 7A');
	});
});

test('a new project saves as v3 with the device key and reopens without a password', async () => {
	let path = '';
	await withApp([], async (app) => {
		path = await createProject(app, 'save-v3', 'Utility Transformer', '3P-Y');
		await addPanel(app, 'Utility Transformer', 'LP-1', '3P-Y', '1');
		await save(app);
	});
	const raw = readFileSync(path, 'utf8');
	const envelope = JSON.parse(raw) as { v: number; payload: string; salt?: string };
	assertEqual(
		[envelope.v, envelope.salt, typeof envelope.payload],
		[3, undefined, 'string'],
		'v3 envelope'
	);
	assert(!raw.includes('LP-1'), 'the file is not plaintext');
	// The app's device key, in this run's own data folder.
	const device_key = readFileSync(
		join(process.env.E2E_HOME ?? '', 'data/me.araopj.heda/heda-d'),
		'utf8'
	).trim();
	const saved = await decryptFilePayload<Saved>(raw, null, device_key);
	assert(
		saved.nodes.some((node) => node.panel_data?.name === 'LP-1'),
		'the file has LP-1'
	);
	await withApp([path], async (app) => {
		await app.waitForToast('Project loaded successfully');
		await app.session.click(treeRow('Utility Transformer'));
		await scheduleRow(app, '1', (row) => row['LOAD DESCRIPTION'] === 'LP-1');
	});
});

test('a webview reload finds the same session', async () => {
	const path = copySample('maple-street-residence', 'reload');
	await withApp([path], async (app) => {
		await unlock(app);
		await openSchedule(app, 'Utility Meter / MDU');
		await scheduleRow(app, '1', (row) => row['LOAD DESCRIPTION'] === 'Main Distribution Board');
		await rename(app, '1', 'Renamed before reload');
		const before = await tableRows(app);
		// A fresh document at /workspace: a reload of a schedule page itself blanks the
		// window (e2e/90-bugs.e2e.ts), so this loads the workspace page anew instead.
		await app.session.execute("location.href = '/workspace'");
		await waitFor('the new document', () =>
			app.session.execute<boolean>("return location.pathname === '/workspace'")
		);
		await app.ready();
		await openSchedule(app, 'Utility Meter / MDU');
		const after = await waitFor('the schedule after the reload', async () => {
			const rows = await tableRows(app);
			return rows.length === before.length ? rows : undefined;
		});
		assertEqual(after, before, 'schedule rows after the reload');
		assertEqual(
			await app.session.findAll("//*[normalize-space(.)='Enter the file password']"),
			[],
			'no password prompt'
		);
	});
});

/** Renames the panel on schedule row `circuit` in its description cell. */
async function rename(app: App, circuit: string, name: string) {
	// Enter commits the new name.
	await app.session.retype(
		`//table//tr[td[1][normalize-space(.)='${circuit}']]//input`,
		`${name}\uE007`
	);
	await app.waitForToast('Panel name updated');
	let seen = '';
	await waitFor(
		'the renamed panel',
		async () => {
			seen = (await scheduleRow(app, circuit))['LOAD DESCRIPTION'];
			return seen === name;
		},
		5_000
	).catch(() => {
		throw new Error(`the renamed panel: expected ${name}, got ${seen}`);
	});
}

/** Saves with the sidebar's Save button and waits for the header's "Saved". */
async function save(app: App) {
	await app.session.click(`//*[@data-sidebar='sidebar']${byText('Save', 'button')}`);
	await app.session.find("//*[@role='status'][normalize-space(.)='Saved']");
}
