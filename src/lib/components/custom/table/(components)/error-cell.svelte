<script lang="ts" module>
	interface Props {
		tooltip_content: string;
		trigger_value: string;
		/** `error` (the default) breaks a rule, in red; `note` is what a rule asks of a
		 * compliant value, shown plainly. */
		tone?: 'error' | 'note';
	}
</script>

<script lang="ts">
	import { InfoIcon } from '#lib/assets/icons.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { cn } from '#lib/utils/index.js';

	let { trigger_value, tooltip_content, tone = 'error' }: Props = $props();
</script>

<div class="grid w-full place-content-center">
	<Tooltip.Root>
		<Tooltip.Trigger>
			<p
				class={cn(
					'flex items-center gap-1.75 text-center',
					tone === 'error' ? 'text-destructive' : 'text-foreground'
				)}
			>
				{trigger_value}
				<InfoIcon class="size-3.5" />
			</p>
		</Tooltip.Trigger>
		<Tooltip.Content
			class={tone === 'error' ? 'bg-destructive text-destructive-foreground' : undefined}
		>
			{tooltip_content}
		</Tooltip.Content>
	</Tooltip.Root>
</div>
