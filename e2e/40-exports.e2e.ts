// Flow 8: the files the engine writes (heda_file), asked for through the page's real
// IPC: native save dialogs are out of WebDriver's reach, and the bytes are the point.
import { assert, assertEqual, copySample, golden, test, unlock, type App, withApp } from './app.js';

const SAMPLE = 'meridian-office-building';

test('exports the workbook, the sheet set and the riser, byte for byte the same twice', async () => {
	const { root_id } = golden<{ root_id: string }>(SAMPLE);
	const path = copySample(SAMPLE, 'exports');
	await withApp([path], async (app) => {
		await unlock(app);

		const workbook = await twice(app, 'workbook', {
			kind: 'LOAD_SCHEDULE',
			node_id: root_id,
			title: 'Meridian load schedule',
			date: '2026-12-04'
		});
		assertEqual(workbook.subarray(0, 2).toString('latin1'), 'PK', 'xlsx is a zip');
		assert(workbook.includes('xl/workbook.xml'), 'the zip holds xl/workbook.xml');

		const pdf = await twice(app, 'sheet_set', {
			project_name: 'Meridian Office Building',
			date: '2026-12-04'
		});
		assertEqual(pdf.subarray(0, 5).toString('latin1'), '%PDF-', 'PDF header');
		const pages = /\/Type\s*\/Pages\b[^]*?\/Count\s+(\d+)/.exec(pdf.toString('latin1'));
		assert(pages && Number(pages[1]) > 0, `the PDF has pages (${pages?.[1]})`);

		const svg = (await twice(app, 'riser_svg', { node_id: root_id })).toString('utf8');
		assert(svg.startsWith('<svg') || svg.includes('<svg '), 'riser is an SVG');
		assert(svg.includes('Main Switchboard'), 'the riser names the main switchboard');
	});
});

/** Asks for the file twice and checks the engine wrote the same bytes both times. */
async function twice(app: App, command: string, args: object) {
	const first = await app.engineFile(command, args);
	const second = await app.engineFile(command, args);
	assert(first.length > 0, `${command} wrote bytes`);
	assert(
		first.equals(second),
		`${command} is deterministic (${first.length} vs ${second.length} bytes)`
	);
	return first;
}
