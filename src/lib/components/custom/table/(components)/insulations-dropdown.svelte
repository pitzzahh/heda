<script lang="ts" module>
	import type { PhaseLoadSchedule } from '#lib/types/schedule.js';

	interface Props {
		/** The circuit's breaker rating. */
		at: number;
		type: 'conductor' | 'egc';
		current_insulation: string;
		node: PhaseLoadSchedule;
	}

	/**
	 * PEC 2017 1.10.1.15(C)(1)(b): terminations of circuits rated over 100 A take conductors
	 * rated 75 °C or more, so a 60 °C insulation (TW) is not offered there; the engine shows
	 * one already on such a circuit as unsizable. An EGC is not held to this. The rating and
	 * the 100 A split come from the engine catalog (`insulations`, `tw_barred_over_a`).
	 */
	export function isTwBarred(
		type: Props['type'],
		at: number,
		insulation_temperature_c: number,
		tw_barred_over_a: number
	) {
		return type === 'conductor' && at > tw_barred_over_a && insulation_temperature_c < 75;
	}
</script>

<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { changeInsulation } from '#lib/db/mutations/index.js';
	import { getCatalog } from '#lib/core/catalog.js';
	import { toast } from 'svelte-sonner';

	let { at, type, current_insulation, node }: Props = $props();
	// User picks override until undo/redo recomputes it.
	let selected_insulation = $derived(current_insulation);

	const { insulations, tw_barred_over_a } = getCatalog();
	const insulations_to_map = $derived(
		insulations.filter(
			(insulation) => !isTwBarred(type, at, insulation.temperature_c, tw_barred_over_a)
		)
	);

	async function handleChangeInsulation(insulation: string) {
		await changeInsulation({ node_id: node.id, insulation, type });
	}
</script>

<Select.Root
	type="single"
	bind:value={selected_insulation}
	onOpenChange={(value) => {
		if (!value && current_insulation !== selected_insulation) {
			handleChangeInsulation(selected_insulation);
			toast.success(
				`${type === 'conductor' ? "Conductor's" : "EGC's"} insulation changed from ${current_insulation} to ${selected_insulation}`
			);
		}
	}}
>
	<Select.Trigger size="sm" class="w-26.25 text-xs">
		{#if selected_insulation}
			{selected_insulation}
		{:else}
			Select an insulation
		{/if}
	</Select.Trigger>
	<Select.Content class="text-sm">
		{#each insulations_to_map as insulation (insulation.value)}
			<Select.Item value={insulation.value} disabled={selected_insulation === insulation.value}>
				{insulation.label}
			</Select.Item>
		{/each}
	</Select.Content>
</Select.Root>
