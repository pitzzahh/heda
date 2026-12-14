<script lang="ts" module>
	import type { Snippet } from 'svelte';

	interface Props<T> {
		items: T[];
		/** Stable key of an item (its node id). */
		key: (item: T) => string;
		/** A card's height before it is measured. */
		estimate_size: number;
		/** Scrolls with the cards as item 0, so the window's offsets stay true. */
		intro: Snippet;
		card: Snippet<[T]>;
		/** Shown below the intro when there are no items. */
		empty?: Snippet;
	}

	const INTRO_KEY = 'intro';
</script>

<script lang="ts" generics="T">
	import { VirtualWindow } from '#lib/hooks/virtual-window.svelte.js';

	let { items, key, estimate_size, intro, card, empty }: Props<T> = $props();

	// Mount snapshot: a list keeps its estimate.
	const virtual = new VirtualWindow({
		estimate_size: buildEstimate(),
		overscan: 4,
		initial_render_count: 6,
		get_item_key: (index) => {
			if (index === 0) return INTRO_KEY;
			const item = items[index - 1];
			return item === undefined ? index : key(item);
		}
	});

	// Mounts the external virtualizer; returns its observer cleanup on teardown.
	$effect(() => virtual.mount());

	// Syncs the item count (intro + cards) into virtual-core's imperative lifecycle.
	$effect(() => virtual.sync(items.length + 1));

	function buildEstimate() {
		return estimate_size;
	}
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-y-auto" {@attach virtual.attach_scroll_element}>
	<div style:padding-top="{virtual.padding_start}px" style:padding-bottom="{virtual.padding_end}px">
		{#each virtual.visible_items as entry (entry.key)}
			{@const item = items[entry.index - 1]}
			<!-- Spacing is padding, not a flex gap, so the measured height includes it. -->
			<div {@attach virtual.measure} data-index={entry.index} class="pb-4">
				{#if entry.index === 0}
					{@render intro()}
				{:else if item !== undefined}
					{@render card(item)}
				{/if}
			</div>
		{/each}
	</div>
	{#if items.length === 0}
		{@render empty?.()}
	{/if}
</div>
