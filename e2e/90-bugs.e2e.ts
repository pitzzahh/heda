// App bugs the flows ran into, each as the assertion that should hold. They fail
// until the app is fixed; delete a test's note here once it passes.
import {
	assertEqual,
	addLoad,
	addPanel,
	assert,
	copySample,
	openSchedule,
	scheduleRow,
	isDisabled,
	createProject,
	FAN,
	dialogButton,
	field,
	menuItem,
	option,
	test,
	treeActions,
	treeRow,
	unlock,
	withApp
} from './app.js';

const ROOT = 'Utility Transformer';

// Bug: a custom load whose Continuous box was never touched shows the box unticked,
// yet Save answers "Form is invalid" (the field is `undefined`, the schema wants a
// boolean) and marks "Continuous" red with no message.
test('saves a custom load left not continuous', async () => {
	await withApp([], async (app) => {
		const s = app.session;
		await createProject(app, 'continuous', ROOT, '3P-Y');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await s.click(treeActions('LP-1'));
		await s.click(menuItem('Add Load'));
		await s.click(dialogButton('Custom'));
		// Length has no default and is required; only Continuous stays untouched.
		await s.type(field('Length (m)'), '20');
		await s.type(field('Load description'), 'Lights');
		await s.type(field('QTY'), '10');
		await s.click(field('Load type'));
		await s.click(option('Lighting Load'));
		await s.type(`//input[@name='["varies"]']`, '100');
		await s.click(dialogButton('Save'));
		await app.waitForToast('Lights added');
	});
});

// Bug: in "Update a Panel", picking another "Supply from" leaves Save disabled
// (`!form.isDirty`: the supply is not a form field), so a panel cannot be moved
// without also changing one of its fields.
test('moves a panel by its supply alone', async () => {
	await withApp([], async (app) => {
		const s = app.session;
		await createProject(app, 'move', ROOT, '3P-Y');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await addPanel(app, ROOT, 'LP-2', '3P-Y', '2');
		await s.click(treeActions('LP-2'));
		await s.click(menuItem('Edit LP-2'));
		await s.click("//*[@role='dialog']//dd//button[@role='combobox']");
		await s.click(option('LP-1'));
		assert(!(await isDisabled(app, dialogButton('Save'))), 'Save is on after picking LP-1');
		await s.click(dialogButton('Save'));
		await app.waitForToast('Panel updated successfully');
		await s.click(treeRow('LP-1'));
	});
});

// Bug: reloading the window on a schedule page (/workspace/load-schedule/<id>) leaves
// it blank. The prerendered fallback page loads its modules relative to the page,
// `./_app/...`, which there resolves to /workspace/load-schedule/_app/..., and the
// asset handler answers that with the HTML page instead of the script.
test('a reload on a schedule page shows the schedule again', async () => {
	const path = copySample('maple-street-residence', 'reload-schedule');
	await withApp([path], async (app) => {
		await unlock(app);
		await openSchedule(app, 'Utility Meter / MDU');
		await scheduleRow(app, '1');
		await app.session.execute('location.reload()');
		await app.ready();
		await scheduleRow(app, '1', (row) => row['LOAD DESCRIPTION'] === 'Main Distribution Board');
	});
});

// Bug: a three-phase motor's VA shows unrounded. 5 hp at 400 V is 9.7 A (Table
// 4.30.14.4), 400 × 1.732 × 9.7 = 6720.16 VA; the cell reads 6720.159999999999 (and
// so does the panel total).
test("shows a three-phase motor's VA rounded", async () => {
	await withApp([], async (app) => {
		await createProject(app, 'motor-va', ROOT, '3P-Y');
		await addPanel(app, ROOT, 'LP-1', '3P-Y', '1');
		await addLoad(app, 'LP-1', FAN);
		await app.session.click(treeRow('LP-1'));
		const fan = await scheduleRow(app, '3');
		assertEqual(fan['APPARENT POWER (VA)'], '6720.16', '3P motor VA as displayed');
	});
});

// Finding: samples/README.md says the samples open converting nothing, but they are
// at pec_2017_revision 2 and the engine is at 4 (defaults.rs PEC_2017_REVISION), so
// every sample opens as "Sizes recalculated with PEC 2017" and Unsaved. Regenerating
// the samples (bun scripts/make-sample-files.ts) should make this pass.
test('a sample opens with nothing to recalculate', async () => {
	await withApp([copySample('sunrise-apartment-7a', 'revision')], async (app) => {
		await unlock(app);
		await app.session.find("//*[@role='status'][normalize-space(.)='Saved']");
		const toasts = await app.toasts();
		assert(
			!toasts.some((toast) => toast.includes('Sizes recalculated')),
			`no recalculation toast: ${JSON.stringify(toasts)}`
		);
	});
});
