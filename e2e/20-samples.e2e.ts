// Flows 4-5: opening the samples (v2, sealed with the sample password) through the
// command line, as a file manager does, and a v3 file sealed on another device.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { bytesToBase64 } from '#lib/helpers/security/index.js';
import { decryptFilePayload, packFileV3 } from '#lib/helpers/file/format.js';
import {
	assertEqual,
	copySample,
	dialogButton,
	filesDir,
	golden,
	openSchedule,
	ROOT,
	SAMPLE_PASSWORD,
	scheduleRow,
	tableRows,
	test,
	treeRow,
	unlock,
	type App,
	type Row,
	withApp
} from './app.js';
import { waitFor } from './webdriver.js';

type GoldenRow = {
	circuit_number: number;
	va: number;
	current: number;
	at: number;
	node_type: string;
	panel_data?: { name: string };
};
type Golden = { root_id: string; load_schedules: Record<string, GoldenRow[]> };
type SampleFile = {
	nodes: {
		id: string;
		node_type: string;
		parent_id?: string;
		circuit_number?: number;
		highest_unit_form?: { distribution_unit: string };
		panel_data?: { name: string };
	}[];
};

const SMALL = [
	'sunrise-apartment-7a',
	'maple-street-residence',
	'meridian-office-building',
	'northpoint-cold-storage'
];
const LARGE = ['harborview-residences', 'meridian-business-park'];

for (const sample of SMALL) {
	test(`opens ${sample} and shows its golden schedules`, async () => {
		const path = copySample(sample);
		const file = await sampleFile(sample);
		const { root_id, load_schedules } = golden<Golden>(sample);
		await withApp([path], async (app) => {
			await unlock(app);
			// The root's schedule, then the first panel's below it.
			const root = file.nodes.find((node) => node.id === root_id);
			await expectSchedule(
				app,
				root?.highest_unit_form?.distribution_unit ?? '',
				load_schedules[root_id]
			);
			const panel = load_schedules[root_id].find((row) => row.node_type === 'panel');
			const panel_rows = Object.entries(load_schedules).find(
				([id]) =>
					file.nodes.find((node) => node.id === id)?.panel_data?.name === panel?.panel_data?.name
			)?.[1];
			if (panel?.panel_data && panel_rows) {
				await expectSchedule(app, panel.panel_data.name, panel_rows);
			}
		});
	});
}

for (const sample of LARGE) {
	test(`opens ${sample}; its root schedule lists the boards it feeds`, async () => {
		const path = copySample(sample);
		const file = await sampleFile(sample);
		const root = file.nodes.find((node) => node.node_type === 'root');
		const fed = file.nodes.filter((node) => node.parent_id === root?.id);
		await withApp([path], async (app) => {
			await unlock(app, SAMPLE_PASSWORD, 120_000);
			await app.session.click(treeRow(root?.highest_unit_form?.distribution_unit ?? ''));
			// The table renders only the rows in view, so check those.
			const rows = await waitFor(
				'the root schedule',
				async () => {
					const shown = await tableRows(app);
					return shown.length > 0 ? shown : undefined;
				},
				60_000
			);
			for (const row of rows) {
				const node = fed.find((n) => String(n.circuit_number) === row['CRKT #']);
				assertEqual(
					row['LOAD DESCRIPTION'],
					node?.panel_data?.name,
					`${sample} circuit ${row['CRKT #']}`
				);
			}
		});
	});
}

test('a wrong password is refused and the file is left as it was', async () => {
	const path = copySample('sunrise-apartment-7a', 'wrong-password');
	await withApp([path], async (app) => {
		await app.session.find(byTitle);
		await app.session.type("//*[@role='dialog']//input[@type='password']", 'not-the-password');
		await app.session.click(dialogButton('Unlock file'));
		await app.waitForText('Wrong password. Try again.');
		await app.session.find(byTitle);
	});
	assertEqual(
		readFileSync(path, 'utf8'),
		readFileSync(join(ROOT, 'samples/sunrise-apartment-7a.heda'), 'utf8'),
		'file bytes'
	);
});

test("a file sealed with another device's key says so", async () => {
	const data = await sampleFile('sunrise-apartment-7a');
	const other_key = bytesToBase64(crypto.getRandomValues(new Uint8Array(32)));
	const path = join(filesDir(), 'other-device.heda');
	writeFileSync(path, await packFileV3(data, other_key));
	await withApp([path], async (app) => {
		await app.waitForToast('File was encrypted on another device');
	});
});

const byTitle = "//*[@role='dialog']//*[normalize-space(.)='Enter the file password']";

/** Opens `unit`'s schedule and compares it with the golden rows, circuit by circuit. */
async function expectSchedule(app: App, unit: string, rows: GoldenRow[]) {
	await openSchedule(app, unit);
	for (const row of rows) {
		const shown = await scheduleRow(app, String(row.circuit_number));
		assertEqual(
			cells(shown),
			[String(row.va), String(row.current), String(row.at)],
			`${unit} circuit ${row.circuit_number} VA, A, AT`
		);
	}
	assertEqual((await tableRows(app)).length, rows.length, `${unit} circuit count`);
}

function cells(row: Row) {
	return [row['APPARENT POWER (VA)'], row['CURRENT (A)'], row.AT];
}

function sampleFile(sample: string) {
	const raw = readFileSync(join(ROOT, 'samples', `${sample}.heda`), 'utf8');
	return decryptFilePayload<SampleFile>(raw, SAMPLE_PASSWORD);
}
