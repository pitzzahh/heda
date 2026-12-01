<script lang="ts" module>
	import type { PhaseLoadSchedule } from '#lib/types/schedule.js';

	interface Props {
		kaic: number;
		node: PhaseLoadSchedule;
	}
</script>

<script lang="ts">
	import { updateInterruptingRating } from '#lib/db/mutations/index.js';
	import { toast } from 'svelte-sonner';

	let { kaic, node }: Props = $props();
	// Writable derived: the draft follows the stored rating (undo/redo) until the user types.
	let kaic_value = $derived<number | null>(kaic);
	// PEC 2017 1.10.1.9: "sufficient for the nominal circuit voltage"; a breaker's kA differs between 230 V and 400 V.
	const hint = $derived(
		`Interrupting rating (kA) at the circuit's nominal voltage${node.voltage ? `, ${node.voltage} V` : ''} (PEC 2017 1.10.1.9)`
	);

	/** Saves on blur; a cleared or non-positive draft falls back to the stored rating. */
	async function commit() {
		if (kaic_value === kaic) return;
		if (!kaic_value || kaic_value <= 0) {
			kaic_value = kaic;
			return;
		}
		const value = kaic_value;
		const updated = await updateInterruptingRating({ node_id: node.id, kaic: value });
		if (!updated) {
			kaic_value = kaic;
			toast.warning('Failed to update the interrupting rating');
			return;
		}
		toast.success(`Interrupting rating set to ${value} kA`);
	}
</script>

<input
	type="number"
	min="0"
	step="any"
	aria-label={hint}
	title={hint}
	bind:value={kaic_value}
	onblur={commit}
	onkeydown={(e) => {
		if (e.key === 'Enter') e.currentTarget.blur();
		if (e.key === 'Escape') {
			kaic_value = kaic;
			e.currentTarget.blur();
		}
	}}
	class="w-16 [appearance:textfield] bg-transparent p-2 text-center outline-primary focus:outline [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
/>
