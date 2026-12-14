// Flows 1-3: a new project through the home page, tree edits through the sidebar
// and the schedule, undo/redo, and an edit the engine refuses.
import {
	addLoad,
	addPanel,
	FAN,
	LIGHTS,
	PUMP,
	assert,
	assertEqual,
	createProject,
	dialogButton,
	field,
	isDisabled,
	menuItem,
	option,
	REDO,
	scheduleRow,
	tableFooter,
	tableRows,
	test,
	treeActions,
	treeRow,
	UNDO,
	type App,
	withApp
} from './app.js';
import { waitFor } from './webdriver.js';

const ROOT = 'Utility Transformer';

test('a new 3P-Y project sizes its circuits to PEC 2017', async () => {
	await withApp([], async (app) => {
		await createProject(app, 'sizing', ROOT, '3P-Y');
		await app.waitForText('400Y/230 V');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await addLoad(app, 'LP-1', LIGHTS);
		await addLoad(app, 'LP-1', PUMP);
		await addLoad(app, 'LP-1', FAN);
		await app.session.click(treeRow('LP-1'));

		// 10 × 100 VA = 1000 VA on one phase at 230 V: 1000 / 230 = 4.35 A; the smallest
		// standard rating, 15 A (Table 2.40.1.6(A)), covers it.
		const lights = await scheduleRow(app, '1');
		assertEqual(pick(lights), ['1000', '230', '4.35', '15', '1'], 'lighting row');
		// 1 hp single-phase at 230 V: 8.0 A (Table 4.30.14.2), 230 × 8 = 1840 VA; the
		// inverse time breaker takes 250 % (Table 4.30.4.2): 20 A, a standard rating.
		const pump = await scheduleRow(app, '2');
		assertEqual(pick(pump), ['1840', '230', '8', '20', '1'], '1P motor row');
		// 5 hp three-phase at 400 V: 9.7 A (Table 4.30.14.4, 400 V column); 400 × 1.732 ×
		// 9.7 = 6720.16 VA, 2240.05 per phase; 250 % × 9.7 = 24.25 A → 25 A (2.40.1.6(A)).
		// (Its VA cell is checked in e2e/90-bugs.e2e.ts.)
		const fan = await scheduleRow(app, '3');
		assertEqual(
			[fan.A, fan.B, fan.C, fan['CURRENT (A)'], fan.AT, fan.POLE],
			['2240.05', '2240.05', '2240.05', '9.7', '25', '3'],
			'3P motor row'
		);
	});
});

test('the main of the first panel follows the most loaded phase', async () => {
	await withApp([], async (app) => {
		await createProject(app, 'feeder', ROOT, '3P-Y');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await addLoad(app, 'LP-1', LIGHTS);
		await addLoad(app, 'LP-1', PUMP);
		await addLoad(app, 'LP-1', FAN);
		await app.session.click(treeRow('LP-1'));
		await scheduleRow(app, '3');
		// Phase A carries 1000 + 1840 + 2240.05 = 5080.05 VA: 5080.05 / 230 = 22.09 A. A
		// service disconnect with more than two circuits is 60 A at least (2.30.6.10).
		const footer = await tableFooter(app);
		for (const value of ['5080.05', '22.09', '60']) {
			assert(footer.includes(value), `main footer ${JSON.stringify(footer)} lacks ${value}`);
		}
	});
});

test('edits, copies, moves and removes panels; undo and redo replay them', async () => {
	await withApp([], async (app) => {
		const s = app.session;
		await createProject(app, 'edits', ROOT, '3P-Y');
		await waitFor('undo off on a new project', () => isDisabled(app, UNDO));
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		assert(!(await isDisabled(app, UNDO)), 'undo is on after an edit');
		await addLoad(app, 'LP-1', LIGHTS);

		// Edit a field: the load's quantity, 10 → 20, gives 2000 VA and 2000 / 230 = 8.7 A.
		await s.click(treeRow('LP-1'));
		await openRowAction(app, '1', 'Update');
		await s.type(field('QTY'), '20');
		await s.click(dialogButton('Save'));
		await scheduleRow(app, '1', (row) => row['APPARENT POWER (VA)'] === '2000');
		assertEqual((await scheduleRow(app, '1'))['CURRENT (A)'], '8.7', 'updated current');

		// Undo puts the 10 back, redo the 20.
		await s.click(UNDO);
		await scheduleRow(app, '1', (row) => row['APPARENT POWER (VA)'] === '1000');
		await s.click(REDO);
		await scheduleRow(app, '1', (row) => row['APPARENT POWER (VA)'] === '2000');
		await waitFor('redo off at the newest edit', () => isDisabled(app, REDO));

		// Copy LP-1: the copy is circuit 2 of the root, then renamed in the schedule.
		await s.click(treeActions('LP-1'));
		await s.click(menuItem('Copy Panel'));
		await s.click(treeRow(ROOT));
		const copy = await scheduleRow(app, '2');
		assertEqual(copy['LOAD DESCRIPTION'], 'LP-1', 'the copy keeps the name');
		await s.retype(
			"//table//tr[td[1][normalize-space(.)='2']]//input",
			'LP-2\uE007' // Enter commits the name
		);
		await s.find(treeRow('LP-2'));

		// Move LP-2 under LP-1, as its circuit 3 (see e2e/90-bugs.e2e.ts for a move alone).
		await s.click(treeActions('LP-2'));
		await s.click(menuItem('Edit LP-2'));
		await s.click("//*[@role='dialog']//dd//button[@role='combobox']");
		await s.click(option('LP-1'));
		await s.type(field('Circuit number'), '3');
		await s.click(dialogButton('Save'));
		await app.waitForToast('Panel updated successfully');
		await s.click(treeRow('LP-1'));
		await scheduleRow(app, '3', (row) => row['LOAD DESCRIPTION'] === 'LP-2');
		await s.click(treeRow(ROOT));
		await waitFor('LP-2 gone from the root', async () =>
			(await tableRows(app)).every((row) => row['LOAD DESCRIPTION'] !== 'LP-2')
		);

		// Remove LP-2, then undo and redo the removal.
		await s.click(treeActions('LP-2'));
		await s.click(menuItem('Remove Panel'));
		await s.click(dialogButton('Remove Panel'));
		await waitFor('LP-2 removed', async () => (await s.findAll(treeRow('LP-2'))).length === 0);
		await s.click(UNDO);
		await s.find(treeRow('LP-2'));
		await s.click(REDO);
		await waitFor(
			'LP-2 removed again',
			async () => (await s.findAll(treeRow('LP-2'))).length === 0
		);
	});
});

test('an edit the engine refuses shows its reason and changes nothing', async () => {
	await withApp([], async (app) => {
		const s = app.session;
		await createProject(app, 'refusal', ROOT, '3P-Y');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await addLoad(app, 'LP-1', FAN);
		// A single-phase LP-1 could not feed its three-phase motor (heda's supply rules,
		// crates/heda-core/src/phases.rs `supply_error`).
		await s.click(treeActions('LP-1'));
		await s.click(menuItem('Edit LP-1'));
		await s.click(field('Phase'));
		await s.click(option('1P'));
		await s.click(dialogButton('Save'));
		await app.waitForToast('This panel feeds three-phase circuits, so it must stay three-phase.');
		await s.click(dialogButton('Cancel'));
		await s.click(treeRow('LP-1'));
		const fan = await scheduleRow(app, '3');
		assertEqual([fan.PHASE, fan.POLE], ['ABC', '3'], 'the motor stays three-phase');
		// The refusal is no step: one undo takes back the motor, the edit before it.
		await s.click(UNDO);
		await waitFor('the motor undone', async () =>
			(await tableRows(app)).every((row) => row['CRKT #'] !== '3')
		);
	});
});

function pick(row: Record<string, string>) {
	return [row['APPARENT POWER (VA)'], row['VOLTAGE (V)'], row['CURRENT (A)'], row.AT, row.POLE];
}

/** Opens the ACTIONS menu of schedule row `circuit` and picks `action`. */
async function openRowAction(app: App, circuit: string, action: string) {
	await app.session.click(
		`//table//tr[td[1][normalize-space(.)=${JSON.stringify(circuit)}]]/td[last()]//button`
	);
	await app.session.click(menuItem(action));
}
