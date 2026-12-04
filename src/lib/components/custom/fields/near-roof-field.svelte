<script lang="ts" module>
	import type { FormStore } from '@formisch/svelte';

	interface Props {
		form: FormStore;
	}
</script>

<script lang="ts">
	import { Field } from '@formisch/svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import { Label } from '#lib/components/ui/label/index.js';

	let { form }: Props = $props();
</script>

<Field of={form} path={['near_roof']}>
	{#snippet children(field)}
		<div class="flex min-w-0 flex-col gap-2">
			<Label>On a rooftop</Label>
			<div class="flex h-9 items-center">
				<Checkbox checked={field.input === true} onCheckedChange={(v) => field.onInput(v)} />
			</div>
			<p class="text-[0.8rem] text-muted-foreground">
				In sunlight less than 23 mm above the roof: the ambient takes 33 °C more (PEC 2017
				3.10.2.6(B)(3)(c)), and the raceway is a wet location for THWN or THWN-2 (3.0.1.9).
			</p>
		</div>
	{/snippet}
</Field>
