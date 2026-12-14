<script lang="ts" module>
	interface Props {
		at: string;
		has_greater_child_at: boolean;
		/** What a rule asks of this main (the engine's breaker note), shown plainly beside
		 * a greater child AT's error. */
		note?: string;
	}
</script>

<script lang="ts">
	import { InfoIcon } from '#lib/assets/icons.js';
	import { cn } from '#lib/utils/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';

	let { at, has_greater_child_at, note }: Props = $props();
	const has_note = $derived(!!note);
</script>

<Tooltip.Root>
	<Tooltip.Trigger>
		<p class={cn('flex items-center gap-1.75', has_greater_child_at && 'text-destructive')}>
			{at}
			<InfoIcon
				class={cn('size-3.5', {
					hidden: !has_greater_child_at && !has_note
				})}
			/>
		</p>
	</Tooltip.Trigger>
	{#if has_greater_child_at}
		<Tooltip.Content class="bg-destructive text-destructive-foreground">
			The AT of this unit should be greater than its loads
		</Tooltip.Content>
	{:else if note}
		<Tooltip.Content>
			{note}
		</Tooltip.Content>
	{/if}
</Tooltip.Root>
