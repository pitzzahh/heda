<script lang="ts" module>
	import type { FormStore } from '@formisch/svelte';
	import type { FormLoadTypeOption } from '../generic-phase-main-load-form.svelte';
	import type { MotorTable } from '#lib/types/catalog.js';

	interface Props {
		form: FormStore;
		load_type: FormLoadTypeOption | undefined;
		varies_label: string;
		/** Horsepower → full-load current table for the selected motor type, in the table's order. */
		hp_currents: MotorTable;
	}
</script>

<script lang="ts">
	import { Field, getInput } from '@formisch/svelte';
	import { default_load_types } from '#lib/constants.js';
	import { CaretUpDownIcon, CheckIcon } from '#lib/assets/icons.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { selectTrigger } from '#lib/components/ui/select/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import * as Command from '#lib/components/ui/command/index.js';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.js';
	import FieldErrors from '#lib/components/custom/field-errors.svelte';
	import { formatFraction } from '#lib/utils/format.js';
	import { cn } from '#lib/utils/index.js';
	import { useId } from 'bits-ui';
	import { tick } from 'svelte';

	let { form, load_type, varies_label, hp_currents }: Props = $props();

	const hp_options = $derived(hp_currents.map(([hp]) => hp));
	const selected_load_type = $derived(getInput(form, { path: ['load_type'] }));
	const selected_equipment = $derived(getInput(form, { path: ['equipment'] }));

	let open = $state(false);
	const trigger_id = useId();

	function closeAndFocus() {
		open = false;
		tick().then(() => {
			document.getElementById(trigger_id)?.focus();
		});
	}
</script>

<Field of={form} path={['varies']}>
	{#snippet children(field)}
		<div
			class={cn('flex min-w-0 flex-col gap-2', { 'cursor-not-allowed': load_type === 'DEFAULT' })}
		>
			{#if varies_label === 'Horsepower Rating'}
				<Popover.Root bind:open>
					<Label class={cn(field.errors && 'text-destructive')}>{varies_label}</Label>
					<Popover.Trigger
						id={trigger_id}
						class={cn(
							selectTrigger(),
							'w-full min-w-0 justify-between',
							!field.input && 'text-muted-foreground',
							{ 'cursor-not-allowed': load_type === 'DEFAULT' }
						)}
						disabled={load_type === 'DEFAULT'}
						role="combobox"
					>
						{@const varies_output = hp_currents.find(([hp]) => hp === field.input)?.[1]}
						{#if field.input}
							<p class="min-w-0 flex-1 truncate text-left">
								<!-- eslint-disable-next-line svelte/no-at-html-tags -- formatFraction escapes input; only matched digits reach the markup -->
								{@html formatFraction(field.input as string)}
								({varies_output})
							</p>
						{:else}
							<span class="min-w-0 flex-1 truncate text-left"
								>Select a {varies_label.toLowerCase()}</span
							>
						{/if}
						<CaretUpDownIcon class="ml-2 size-4 shrink-0 opacity-50" />
					</Popover.Trigger>
					<Popover.Content class="w-auto p-0">
						<Command.Root>
							<Command.Input
								autofocus
								placeholder="Search a {varies_label.toLowerCase()}..."
								class="h-9"
							/>
							<Command.Empty>No {varies_label.toLowerCase()} found.</Command.Empty>
							<Command.Group>
								<ScrollArea class="h-64 pr-2.5">
									{#each hp_options as hp_current_rating (hp_current_rating)}
										<Command.Item
											value={hp_current_rating}
											onSelect={() => {
												field.onInput(hp_current_rating);
												closeAndFocus();
											}}
										>
											<!-- eslint-disable-next-line svelte/no-at-html-tags -- formatFraction escapes input; only matched digits reach the markup -->
											{@html formatFraction(hp_current_rating)}
											<CheckIcon
												class={cn(
													'ml-auto size-4',
													hp_current_rating !== field.input && 'opacity-0'
												)}
											/>
										</Command.Item>
									{/each}
								</ScrollArea>
							</Command.Group>
						</Command.Root>
					</Popover.Content>
				</Popover.Root>
			{:else}
				<Label class={cn(field.errors && 'text-destructive')}>{varies_label}</Label>
				<Input
					{...field.props}
					inputmode="decimal"
					readonly={load_type === 'DEFAULT'}
					class={cn('text-muted-foreground', { 'cursor-not-allowed': load_type === 'DEFAULT' })}
					value={(field.input ?? '') as string}
					placeholder="Enter {varies_label.toLowerCase()}"
				/>
				{#if selected_load_type === default_load_types.THREE_P_EQUIPMENT}
					<p class="text-[0.8rem] text-muted-foreground">
						Volt-amperes, not watts: nameplate amps × line voltage × 1.732 (400 V on 3P-Y, 230 V on
						delta).
					</p>
				{:else if varies_label === 'Unit VA'}
					<p class="text-[0.8rem] text-muted-foreground">
						Volt-amperes, not lamp watts: a luminaire at its maximum VA rating (PEC 2017
						2.20.2.5(D)), ballasts and LED drivers by their ampere ratings (2.20.2.9(B)).
					</p>
				{/if}
				{#if selected_equipment === 'hermetic_compressor'}
					<p class="text-[0.8rem] text-muted-foreground">
						A hermetic motor-compressor is sized on this rated-load current, not the table full-load
						current: conductors at 125 % (PEC 2017 4.40.4.2), breaker at 175 % (4.40.3.2(A)).
					</p>
				{:else if selected_equipment === 'elevator'}
					<p class="text-[0.8rem] text-muted-foreground">
						An elevator motor's conductors are sized at 140 % of this nameplate current (PEC 2017
						6.20.2.3(A)), not the table full-load current.
					</p>
				{:else if selected_load_type === default_load_types.ONE_P_MOTOR__RATED_CURRENT || selected_load_type === default_load_types.THREE_P_MOTOR__RATED_CURRENT}
					<p class="text-[0.8rem] text-muted-foreground">
						Motor conductors are sized on the table full-load current (PEC 2017 4.30.1.6(A)(1),
						Tables 4.30.14.2 and 4.30.14.4), not nameplate amps: the horsepower motor types take the
						table value.
					</p>
				{/if}
			{/if}
			<FieldErrors errors={field.errors} />
		</div>
	{/snippet}
</Field>
