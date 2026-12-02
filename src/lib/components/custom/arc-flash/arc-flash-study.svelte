<script lang="ts" module>
	import type { ArcFlashRow, ArcFlashStatus } from '#lib/types/arc-flash.js';

	type Note = Exclude<ArcFlashStatus['kind'], 'computed'>;

	const NOTES: Record<Note, string> = {
		clearing_time_not_set: 'Clearing time not set',
		no_fault_current: 'No fault current: enter the utility and transformer on Short Circuit',
		single_phase: 'Single-phase: outside IEEE 1584-2002, which covers three-phase faults',
		below_240_v: 'Below 240 V on a transformer under 125 kVA: not required by IEEE 1584-2002',
		outside_range: "Fault current outside IEEE 1584-2002's 0.7-106 kA"
	};

	// A card with its form is about this tall before it is measured.
	const CARD_ESTIMATE_SIZE = 240;
	// The intro paragraph scrolls with the cards as item 0, so the window's offsets stay true.
	const INTRO_KEY = 'intro';

	const amps = (value: number | null) =>
		value == null ? '-' : `${Math.round(value).toLocaleString()} A`;

	/** The result line of a row: energy, boundary and Appendix H category, or why there is none. */
	export function summary(row: ArcFlashRow): string {
		const status = row.status;
		if (status.kind !== 'computed') return NOTES[status.kind];
		const category = status.category ?? 'none (above 100 cal/cm²)';
		return `${status.incident_energy.toFixed(2)} cal/cm² at ${row.working_distance_mm} mm · boundary ${Math.round(status.boundary_mm)} mm · category ${category}`;
	}
</script>

<script lang="ts">
	import { getNode, getArcFlashAsync, getSnapshotRevision } from '#lib/db/queries/index.js';
	import { VirtualWindow } from '#lib/hooks/virtual-window.svelte.js';
	import ArcFlashForm from './arc-flash-form.svelte';

	let rows = $state<ArcFlashRow[]>([]);
	let loaded = $state(false);

	const virtual = new VirtualWindow({
		estimate_size: CARD_ESTIMATE_SIZE,
		overscan: 4,
		initial_render_count: 6,
		get_item_key: (index) => (index === 0 ? INTRO_KEY : (rows[index - 1]?.id ?? index))
	});

	// Mounts the external virtualizer; returns its observer cleanup on teardown.
	$effect(() => virtual.mount());

	// Syncs the item count (intro + cards) into virtual-core's imperative lifecycle.
	$effect(() => virtual.sync(rows.length + 1));

	// The engine answers asynchronously; stale answers are dropped (external async, so an effect).
	$effect(() => {
		const revision = getSnapshotRevision();
		void getArcFlashAsync()
			.then((study) => {
				if (getSnapshotRevision() !== revision) return;
				rows = study;
				loaded = true;
			})
			.catch((error: unknown) => console.error('Arc-flash analysis failed:', error));
	});
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto" {@attach virtual.attach_scroll_element}>
	<div style:padding-top="{virtual.padding_start}px" style:padding-bottom="{virtual.padding_end}px">
		{#each virtual.visible_items as item (item.key)}
			<!-- Spacing is padding, not a flex gap, so the measured height includes it. -->
			<div {@attach virtual.measure} data-index={item.index} class="pb-4">
				{#if item.index === 0}
					<p
						class="rounded-2xl border border-border bg-card px-5 py-4 text-sm text-muted-foreground"
					>
						PEC 2017 1.3.2.1(F)(6) asks for an arc-flash hazard analysis to determine the required
						PPE (Appendix H) in other than dwelling units. heda uses the IEEE Std 1584-2002
						empirical model its FPN No. 3 names: arc in a box, at each panel's bus, from the
						short-circuit study. Read each protecting device's trip curve at the arcing current and
						at 85 % of it, and enter the longer clearing time.
					</p>
				{:else if rows[item.index - 1]}
					{@render card(rows[item.index - 1])}
				{/if}
			</div>
		{/each}
	</div>
	{#if loaded && rows.length === 0}
		<div class="grid flex-1 place-items-center text-sm text-muted-foreground">
			No panel to analyze.
		</div>
	{/if}
</div>

{#snippet card(row: ArcFlashRow)}
	{@const node = getNode(row.id)}
	<section class="grid gap-3 rounded-2xl border border-border bg-card px-5 py-4">
		<div class="flex flex-wrap items-baseline justify-between gap-2">
			<h3 class="font-semibold">
				{row.name}
				<span class="font-normal text-muted-foreground">· {row.at} AT · {row.voltage} V</span>
			</h3>
			<span class="text-xs text-muted-foreground">
				bolted {amps(row.bolted_fault_current)} · arcing {amps(row.arcing_current)}
				{#if row.arcing_current != null}(85 %: {amps(row.arcing_current * 0.85)}){/if}
			</span>
		</div>
		<p
			class={['text-sm', row.status.kind === 'computed' ? 'text-primary' : 'text-muted-foreground']}
		>
			{summary(row)}
		</p>
		{#if row.ppe}
			<p class="text-sm">PPE: {row.ppe}</p>
		{/if}
		{#if row.service_label}
			<p class="text-xs text-muted-foreground">
				Service equipment of 1200 A or more: label it per 1.10.1.17(B) with {row.voltage} V, {amps(
					row.service_fault_current
				)} available, the clearing time, and the date applied (on the sheet set).
			</p>
		{/if}
		<!-- Remount on undo/redo too, so the inputs never show values that were undone. -->
		{#key `${node?.arc_flash_equipment}|${node?.arc_flash_clearing_time}`}
			<ArcFlashForm
				node_id={row.id}
				equipment={node?.arc_flash_equipment}
				clearing_time={node?.arc_flash_clearing_time}
			/>
		{/key}
	</section>
{/snippet}
