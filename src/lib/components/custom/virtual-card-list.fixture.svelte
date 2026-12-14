<script lang="ts">
	import VirtualCardList from './virtual-card-list.svelte';

	let { count }: { count: number } = $props();
	const items = $derived(Array.from({ length: count }, (_, index) => `Card ${index}`));
</script>

<VirtualCardList {items} key={(item) => item} estimate_size={240} {intro} {card} {empty} />

{#snippet intro()}
	<p>Intro</p>
{/snippet}

{#snippet card(item: string)}
	<section>{item}</section>
{/snippet}

{#snippet empty()}
	<p>Nothing</p>
{/snippet}
