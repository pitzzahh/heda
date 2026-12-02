<script lang="ts" module>
	import type { ArcFlashEquipment } from '#lib/types/arc-flash.js';

	interface Props {
		node_id: string;
		equipment: ArcFlashEquipment | undefined;
		clearing_time: number | undefined;
	}

	const EQUIPMENT: { value: ArcFlashEquipment; label: string }[] = [
		{ value: 'panel', label: 'Panelboard (25 mm, 455 mm)' },
		{ value: 'switchgear', label: 'Switchboard (32 mm, 610 mm)' }
	];
</script>

<script lang="ts">
	import { createForm, Field, validate } from '@formisch/svelte';
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import FieldErrors from '#lib/components/custom/field-errors.svelte';
	import { ARC_FLASH_INPUT_SCHEMA } from '#lib/validators/arc-flash.js';
	import { patchNode } from '#lib/db/mutations/nodes.js';
	import { cn } from '#lib/utils/index.js';

	let { node_id, equipment, clearing_time }: Props = $props();
	let saving = $state(false);
	const input_id = $props.id();

	// Mount snapshot; the study remounts this form when the stored values change.
	function buildInitialInput() {
		return { equipment: equipment ?? 'panel', clearing_time };
	}

	const form = createForm({
		schema: ARC_FLASH_INPUT_SCHEMA,
		initialInput: buildInitialInput()
	});

	async function handleSubmit() {
		if (saving) return;
		const result = await validate(form);
		if (!result.success) return;
		saving = true;
		try {
			const next = {
				arc_flash_equipment: result.output.equipment,
				// Blank clears it: the row goes back to "clearing time not set".
				arc_flash_clearing_time: result.output.clearing_time
			};
			const stored = await patchNode(node_id, next);
			// A refused edit or a panel removed meanwhile leaves no node with these values.
			if (stored && stored.arc_flash_clearing_time === next.arc_flash_clearing_time) {
				toast.success('Arc-flash inputs saved');
			} else {
				toast.error('Could not save the arc-flash inputs');
			}
		} finally {
			saving = false;
		}
	}
</script>

<form
	class="flex flex-wrap items-end gap-3"
	onsubmit={(e) => {
		e.preventDefault();
		handleSubmit();
	}}
>
	<Field of={form} path={['equipment']}>
		{#snippet children(field)}
			<fieldset class="flex flex-col gap-2">
				<legend class="mb-2 text-sm font-medium">Equipment class (gap, working distance)</legend>
				<RadioGroup.Root
					value={field.input ?? 'panel'}
					onValueChange={(value) => field.onInput(value as ArcFlashEquipment)}
					class="flex flex-wrap gap-3"
					name={field.props.name}
				>
					{#each EQUIPMENT as option (option.value)}
						<Label class="flex items-center gap-2 font-normal">
							<RadioGroup.Item value={option.value} />
							{option.label}
						</Label>
					{/each}
				</RadioGroup.Root>
				<FieldErrors errors={field.errors} />
			</fieldset>
		{/snippet}
	</Field>
	<Field of={form} path={['clearing_time']}>
		{#snippet children(field)}
			<div class="flex min-w-48 flex-1 flex-col gap-2">
				<Label for={input_id} class={cn(field.errors && 'text-destructive')}>
					Clearing time, from the trip curve
				</Label>
				<InputGroup.Root>
					<InputGroup.Input
						{...field.props}
						id={input_id}
						type="number"
						inputmode="decimal"
						step="any"
						min="0"
						value={field.input ?? ''}
						oninput={(e) => {
							const value = e.currentTarget.valueAsNumber;
							field.onInput(Number.isNaN(value) ? undefined : value);
						}}
						placeholder="Not set"
						invalid={!!field.errors}
					/>
					<InputGroup.Addon align="inline-end">
						<InputGroup.Text>s</InputGroup.Text>
					</InputGroup.Addon>
				</InputGroup.Root>
				<FieldErrors errors={field.errors} />
			</div>
		{/snippet}
	</Field>
	<Button type="submit" size="sm" loading={saving} disabled={!form.isDirty}>Save</Button>
</form>
