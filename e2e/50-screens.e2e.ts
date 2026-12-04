// Flow 9: every main screen of an opened sample renders (withApp fails a test on any
// console error) and shows the engine's numbers, here against the sample's golden.
import {
	assert,
	copySample,
	golden,
	openSchedule,
	scheduleRow,
	test,
	unlock,
	withApp,
	type App
} from './app.js';
import { waitFor } from './webdriver.js';

const SAMPLE = 'meridian-office-building';
const ROOT_UNIT = '500 kVA Pad-Mounted Transformer';

type Golden = {
	voltage_drops: {
		load_description: string;
		percent_voltage_drop: number;
		voltage_at_receiving_end: number;
	}[];
	short_circuits: {
		load_description: string;
		supply_fault_current: number;
		node_fault_current: number;
	}[];
};

test('every screen of a sample renders the engine results', async () => {
	const { voltage_drops, short_circuits } = golden<Golden>(SAMPLE);
	const drop = voltage_drops.find((row) => row.load_description === 'Main Switchboard');
	const fault = short_circuits.find((row) => row.load_description === 'Main Switchboard');
	assert(drop && fault, 'the golden has the Main Switchboard feeder');
	// The tables print fault currents as whole amperes with separators.
	const amps = (value: number) => Math.round(value).toLocaleString('en-US');

	await withApp([copySample(SAMPLE, 'screens')], async (app) => {
		await unlock(app);
		await openSchedule(app, ROOT_UNIT);
		const main = await scheduleRow(app, '1');
		assert(main['LOAD DESCRIPTION'] === 'Main Switchboard', 'root circuit 1 is the switchboard');

		await expectTab(app, 'Voltage Drop', [
			String(drop.percent_voltage_drop),
			String(drop.voltage_at_receiving_end)
		]);
		await expectTab(app, 'Short Circuit', [
			amps(fault.supply_fault_current),
			amps(fault.node_fault_current)
		]);
		await expectTab(app, 'Riser', [
			`Available fault current: ${Math.round(fault.supply_fault_current)} A`,
			`Main: ${main.AT} AT / ${main.AF} AF`
		]);
		// Every panel of this sample is a normal system: nothing to coordinate.
		await expectTab(app, 'Coordination', ['No panel is marked as one of these systems.']);
		// The arc-flash study starts from the bolted fault at each panel's bus.
		await expectTab(app, 'Arc Flash', [`bolted ${amps(fault.node_fault_current)} A`]);

		// Settings (the unlabelled gear before Undo): the project section's generator and solar forms.
		await app.session.click("//button[@aria-label='Undo']/preceding-sibling::button[1]");
		for (const title of ['Standby Generator', 'Solar PV System', 'Auto Save']) {
			await app.waitForText(title);
		}
	});
});

/** Opens a schedule tab and waits until its panel shows every text in `texts`. */
async function expectTab(app: App, tab: string, texts: string[]) {
	await app.session.click(`//*[@role='tab'][normalize-space(.)='${tab}']`);
	await waitFor(`${tab} to show ${JSON.stringify(texts)}`, async () => {
		const shown = await app.session.execute<string>(
			"return document.querySelector('[role=tabpanel][data-state=active]')?.innerText ?? ''"
		);
		return texts.every((text) => shown.includes(text));
	});
}
