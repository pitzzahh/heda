<script lang="ts" module>
	import { default_load_types, default_phases, LOW_SPEED_SYNCHRONOUS } from '#lib/constants.js';
	import type { MotorTable } from '#lib/types/catalog.js';
	import type { GenericPhaseMainLoadSchema } from '#lib/types/load.js';

	interface Props {
		closeDialog: () => void;
		selected_parent_id?: string;
		node_to_edit?: Node;
		action: 'add' | 'edit';
		latest_circuit_node?: Node;
		panel_id_from_tree?: string;
	}

	export type FormLoadTypeOption = 'DEFAULT' | 'CUSTOM';

	const MOTOR_LOAD_TYPES: readonly string[] = [
		default_load_types.ONE_P_MOTOR__RATED_HORSE_POWER,
		default_load_types.ONE_P_MOTOR__RATED_CURRENT,
		default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER,
		default_load_types.THREE_P_MOTOR__RATED_CURRENT
	];

	// Wound-rotor and design letters B, C, D are polyphase motor types (PEC 2017 Table 4.30.4.2).
	const THREE_PHASE_MOTOR_LOAD_TYPES: readonly string[] = [
		default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER,
		default_load_types.THREE_P_MOTOR__RATED_CURRENT
	];

	/** Whether a picked power factor changes a low-speed synchronous motor's current:
	 * Table 4.30.14.4's synchronous column is at 230 V (delta) only, in its 25-200 hp
	 * rows (footnote 1); elsewhere the engine sizes on the induction current and a
	 * picked factor would do nothing. */
	export function synchronousPfApplies(
		supply_phase: string | undefined,
		horsepower: string | undefined,
		synchronous_power_factors: readonly { flc_230: MotorTable }[]
	): boolean {
		return (
			supply_phase === default_phases.THREE_PHASE_DELTA &&
			horsepower !== undefined &&
			synchronous_power_factors.some((option) => option.flc_230.some(([hp]) => hp === horsepower))
		);
	}

	/** Only a motor keeps its nameplate (PEC 2017 4.30.3.2(A)(1)), and only a three-phase one
	 * its type: another load type would carry them along unseen and size a stale overload
	 * relay or breaker if it became that motor again. Likewise only general lighting keeps
	 * its Table 2.20.2.3 occupancy, and neither a motor nor general lighting is an appliance
	 * of Article 2.20 Part III. Equipment stays only on a load of its kind, motor or not,
	 * and never on general lighting (its field is hidden there), and a power factor only
	 * on a low-speed synchronous motor. */
	export function withoutStaleNameplate<
		T extends { load_type: string } & Partial<
			Pick<
				GenericPhaseMainLoadSchema,
				'equipment' | 'motor_type' | 'synchronous_power_factor' | 'continuous'
			>
		>
	>(load_data: T, motor_equipment: readonly string[]): T {
		// Fixed space heating is a continuous load whatever the box says (PEC 2017
		// 4.24.1.3(B)): store it true so the file says what the engine sizes at.
		if (load_data.load_type === default_load_types.HEATING_EQUIPMENT) {
			load_data = { ...load_data, continuous: true };
		}
		if (
			(load_data.load_type !== default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER ||
				load_data.motor_type !== LOW_SPEED_SYNCHRONOUS) &&
			'synchronous_power_factor' in load_data
		)
			load_data = { ...load_data, synchronous_power_factor: undefined };
		if (
			load_data.equipment &&
			(load_data.load_type === default_load_types.GENERAL_LIGHTING ||
				motor_equipment.includes(load_data.equipment) !==
					MOTOR_LOAD_TYPES.includes(load_data.load_type))
		)
			load_data = { ...load_data, equipment: undefined };
		if (load_data.load_type !== default_load_types.GENERAL_LIGHTING && 'occupancy' in load_data)
			load_data = { ...load_data, occupancy: undefined };
		if (
			(load_data.load_type === default_load_types.GENERAL_LIGHTING ||
				MOTOR_LOAD_TYPES.includes(load_data.load_type)) &&
			'appliance' in load_data
		)
			load_data = { ...load_data, appliance: undefined };
		if (THREE_PHASE_MOTOR_LOAD_TYPES.includes(load_data.load_type)) return load_data;
		if (MOTOR_LOAD_TYPES.includes(load_data.load_type))
			return { ...load_data, motor_type: undefined };
		return {
			...load_data,
			nameplate_current: undefined,
			nameplate_marked: undefined,
			motor_type: undefined
		};
	}
</script>

<script lang="ts">
	import { WarningCircleIcon } from '#lib/assets/icons.js';
	import { scale } from 'svelte/transition';
	import { cubicInOut } from 'svelte/easing';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { createForm, Field, getInput, validate } from '@formisch/svelte';
	import { toast } from 'svelte-sonner';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import FieldErrors from '#lib/components/custom/field-errors.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { cn } from '#lib/utils/index.js';
	import { load_type_to_varies_label, load_type_to_quantity_label } from '#lib/constants.js';
	import {
		currentOfHorsepower,
		horsepowerOfCurrent,
		horsepowerTable,
		isThreePhaseSupply,
		supplyPhaseOf
	} from '#lib/utils/computations/index.js';
	import {
		AmbientTempField,
		NearRoofField,
		NumberField
	} from '#lib/components/custom/fields/index.js';
	import {
		DwellingCircuitField,
		LoadDescriptionField,
		LoadTypeField,
		VariesField
	} from './(components)/index.js';
	import { GENERIC_PHASE_MAIN_LOAD_SCHEMA } from '#lib/validators/load.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { getCatalog } from '#lib/core/catalog.js';
	import { page } from '$app/state';
	import { addNode, updateNode } from '#lib/db/mutations/index.js';
	import { checkNodeExists, getNode } from '#lib/db/queries/index.js';
	import { convertToNormalText } from '#lib/utils/format.js';
	import { nodeIdFromRouteId } from '#lib/helpers/navigation.js';
	import type { Node } from '#lib/types/db.js';
	import type { DwellingCircuit, LoadType, QuantityLabel, VariesLabel } from '#lib/types/load.js';
	import { getCollapsiblesState } from '#lib/hooks/node-collapsibles.svelte.js';

	let {
		closeDialog,
		node_to_edit,
		action,
		selected_parent_id,
		latest_circuit_node,
		panel_id_from_tree
	}: Props = $props();

	let collapsibles = getCollapsiblesState();

	function buildInitialInput() {
		// The Continuous box shows unticked, so the form starts at false (v.boolean() needs one).
		if (action !== 'edit')
			return { circuit_number: (latest_circuit_node?.circuit_number ?? 0) + 1, continuous: false };
		if (!node_to_edit || !node_to_edit.load_data) {
			// TODO: Log system error
			toast.warning('Failed to identify the load to edit', {
				description: 'This is a system error and should not be here, the error has been logged.'
			});
			return {};
		}
		const load_data = node_to_edit.load_data;
		const parent_phase = supplyPhaseOf(
			node_to_edit.parent_id ? getNode(node_to_edit.parent_id) : undefined
		);
		return {
			circuit_number: node_to_edit.circuit_number,
			load_description: node_to_edit.load_data.load_description.split(' - ')[1],
			load_type: node_to_edit.load_data.load_type as LoadType,
			quantity: node_to_edit.load_data.quantity,
			// The horsepower as picked; older files kept only its full-load current.
			varies:
				(horsepowerTable(load_data.load_type, parent_phase) && load_data.horsepower) ||
				horsepowerOfCurrent(load_data.load_type, load_data.varies, parent_phase),
			// Absent (an upgraded v1 file) reads as continuous in the engine, so the form
			// starts there: the box (hidden on a motor) can hold the required boolean
			// the schema asks for, and saving an untouched load keeps its sizing.
			continuous: node_to_edit.load_data.continuous ?? true,
			dwelling_circuit: node_to_edit.load_data.dwelling_circuit as DwellingCircuit | undefined,
			nameplate_current: node_to_edit.load_data.nameplate_current,
			nameplate_marked: node_to_edit.load_data.nameplate_marked,
			motor_type: node_to_edit.load_data.motor_type,
			synchronous_power_factor: node_to_edit.load_data.synchronous_power_factor,
			near_roof: node_to_edit.load_data.near_roof,
			occupancy: node_to_edit.load_data.occupancy,
			appliance: node_to_edit.load_data.appliance,
			equipment: node_to_edit.load_data.equipment,
			length: node_to_edit.length
		};
	}

	const form = createForm({
		schema: GENERIC_PHASE_MAIN_LOAD_SCHEMA,
		initialInput: buildInitialInput()
	});

	// The supply is picked outside the form, so a move alone must enable Save too.
	const is_moved = $derived(!!selected_parent_id && selected_parent_id !== node_to_edit?.parent_id);
	let taken_circuit_number = $state(0);
	let submitting = $state(false);
	const is_circuit_number_taken = $derived(
		taken_circuit_number !== 0 &&
			getInput(form, { path: ['circuit_number'] }) === taken_circuit_number
	);

	async function handleSubmit() {
		if (submitting) return;
		const result = await validate(form);
		if (!result.success) {
			toast.error('Form is invalid');
			return;
		}
		const data = result.output;
		submitting = true;

		if (panel_id_from_params || panel_id_from_tree) {
			taken_circuit_number = checkNodeExists({
				circuit_number: data.circuit_number,
				parent_id: selected_parent_id || panel_id_from_tree || panel_id_from_params || '',
				node_id: node_to_edit?.id
			})
				? data.circuit_number
				: 0;

			if (is_circuit_number_taken) {
				toast.warning('Circuit number already exists');
				submitting = false;
				return;
			}

			if (load_type) {
				const load_description = `${data.quantity} - ${data.load_description}`;
				const load_data = withoutStaleNameplate(
					{
						...data,
						load_description,
						config_preference: load_type,

						// Motors picked by horsepower are sized by their full-load current: PEC 2017
						// Table 4.30.14.2 (1P, 230 V), Table 4.30.14.4 at the supply's line voltage (3P).
						// The horsepower stays for the schedule (1.3.2.1(E)(1)(c)).
						...(horsepowerTable(data.load_type, supply_phase) && {
							varies: currentOfHorsepower(data.load_type, data.varies, supply_phase, data),
							horsepower: data.varies,
							// Stored as shown, so the file says what the engine sized it at;
							// where no synchronous value applies, nothing is stored.
							...(sync_pf_applies && {
								synchronous_power_factor: data.synchronous_power_factor ?? default_power_factor
							})
						})
					},
					motor_equipment
				) as GenericPhaseMainLoadSchema & { config_preference: 'CUSTOM' | 'DEFAULT' };
				// The engine refuses a load its panel cannot supply (heda's supply rules).
				if (action === 'add') {
					const parent_id = panel_id_from_tree as string;
					const { error } = await addNode({ load_data, parent_id });
					if (error) return refuse(error);
					toast.success(`${load_description} added successfully`);
					collapsibles.addNodeId(parent_id);
				} else if (node_to_edit && selected_parent_id) {
					const { error } = await updateNode({
						load_data,
						id: node_to_edit.id,
						parent_id: selected_parent_id
					});
					if (error) return refuse(error);
					toast.success('Load updated successfully');
				}
			}
			closeDialog();
		}
		submitting = false;
	}

	function refuse(error: string) {
		toast.error(error);
		submitting = false;
	}

	// The parent node (panel) of the loads, taken from the route id.
	const panel_id_from_params = nodeIdFromRouteId(page.params?.id) || '';
	const supply_phase = $derived(
		supplyPhaseOf(getNode(selected_parent_id || panel_id_from_tree || panel_id_from_params))
	);
	// Three-phase loads need a three-phase panel: 400Y/230 V (PEC 2017 App. D Ex. D6) or 230 V delta (D14).
	const allow_three_phase = $derived(isThreePhaseSupply(supply_phase));
	const is_motor = $derived(
		MOTOR_LOAD_TYPES.includes(getInput(form, { path: ['load_type'] }) ?? '')
	);
	const is_three_phase_motor = $derived(
		THREE_PHASE_MOTOR_LOAD_TYPES.includes(getInput(form, { path: ['load_type'] }) ?? '')
	);
	const is_general_lighting = $derived(
		getInput(form, { path: ['load_type'] }) === default_load_types.GENERAL_LIGHTING
	);
	const is_heating = $derived(
		getInput(form, { path: ['load_type'] }) === default_load_types.HEATING_EQUIPMENT
	);
	const is_low_speed_synchronous = $derived(
		getInput(form, { path: ['load_type'] }) ===
			default_load_types.THREE_P_MOTOR__RATED_HORSE_POWER &&
			getInput(form, { path: ['motor_type'] }) === LOW_SPEED_SYNCHRONOUS
	);
	// The engine's full-load current, which for a low-speed synchronous motor is the
	// synchronous column at its power factor, not the induction one.
	const hp_currents = $derived(
		horsepowerTable(getInput(form, { path: ['load_type'] }), supply_phase, {
			motor_type: getInput(form, { path: ['motor_type'] }),
			synchronous_power_factor: getInput(form, { path: ['synchronous_power_factor'] })
		}) ?? []
	);

	const variesLabel: VariesLabel | 'Varies' = $derived(
		getInput(form, { path: ['load_type'] })
			? load_type_to_varies_label[getInput(form, { path: ['load_type'] }) as LoadType]
			: 'Varies'
	);

	const quantity_label: QuantityLabel | 'QTY' = $derived(
		getInput(form, { path: ['load_type'] })
			? (load_type_to_quantity_label[getInput(form, { path: ['load_type'] }) as LoadType] ?? 'QTY')
			: 'QTY'
	);

	function initialLoadType() {
		return node_to_edit?.load_data?.config_preference as FormLoadTypeOption | undefined;
	}
	let load_type = $state<FormLoadTypeOption | undefined>(initialLoadType());
	const form_id = $props.id();

	const { motor_types, occupancies, appliances, equipment, synchronous_power_factors } =
		getCatalog();
	const default_power_factor = synchronous_power_factors[0].value;
	const sync_pf_applies = $derived(
		is_low_speed_synchronous &&
			synchronousPfApplies(
				supply_phase,
				getInput(form, { path: ['varies'] }),
				synchronous_power_factors
			)
	);
	const motor_equipment = equipment.filter((option) => option.motor).map((option) => option.value);
	const equipment_choices = $derived(equipment.filter((option) => option.motor === is_motor));
</script>

<form
	id={form_id}
	onsubmit={(e) => {
		e.preventDefault();
		handleSubmit();
	}}
>
	{#if is_circuit_number_taken}
		<Alert.Root variant="warning">
			<WarningCircleIcon class="size-4" />
			<Alert.Description
				>Circuit number: {taken_circuit_number} is already present.</Alert.Description
			>
		</Alert.Root>
	{/if}
	<!-- One grid, not two stacked columns, so each pair of fields shares a row. -->
	<div class="mt-2 grid items-start gap-4 *:min-w-0 sm:grid-cols-2">
		<NumberField
			{form}
			path={['circuit_number']}
			label="Circuit number"
			hint="This is the circuit number that will determine the circuit number of the wire to the main."
			placeholder="Enter the circuit number"
			invalid={is_circuit_number_taken}
		/>
		<NumberField
			{form}
			path={['length']}
			label="Length (m)"
			hint="This is the length of the load"
			placeholder="Enter the length"
		/>
		<AmbientTempField {form} />
		<NearRoofField {form} />
	</div>

	{#if !load_type}
		<div class="my-4 flex items-center justify-center gap-3">
			<Button variant="outline" onclick={() => (load_type = 'DEFAULT')}>Default</Button>
			<Button variant="outline" onclick={() => (load_type = 'CUSTOM')}>Custom</Button>
		</div>
	{/if}
	<div
		transition:scale={{
			delay: 250,
			duration: 200,
			easing: cubicInOut
		}}
	>
		{#if load_type === 'DEFAULT' || load_type === 'CUSTOM'}
			{@render SubFields(load_type)}
		{/if}
	</div>
</form>

<!-- The footer sits outside the scroll area, so drawers keep Save in reach. -->
<Dialog.Footer>
	{#if load_type}
		<Button
			variant="ghost"
			class="mr-auto"
			onclick={() =>
				(load_type =
					load_type === 'DEFAULT' ? 'CUSTOM' : load_type === 'CUSTOM' ? 'DEFAULT' : undefined)}
		>
			Change to {load_type === 'DEFAULT'
				? 'Custom'
				: load_type === 'CUSTOM'
					? 'Default'
					: undefined}
		</Button>
	{/if}
	<Button type="button" variant="ghost" onclick={closeDialog}>Cancel</Button>
	<Button
		type="submit"
		form={form_id}
		loading={submitting}
		disabled={action === 'edit' && !form.isDirty && !is_moved}>Save</Button
	>
</Dialog.Footer>

{#snippet SubFields(load_type: FormLoadTypeOption | undefined)}
	<div class="space-y-4">
		<LoadDescriptionField {form} {load_type} />
		<div class="grid grid-cols-2 gap-4 *:min-w-0 sm:grid-cols-4">
			<NumberField
				{form}
				path={['quantity']}
				label={quantity_label}
				placeholder="Enter {convertToNormalText(quantity_label)}"
			/>
			<VariesField {form} {load_type} varies_label={variesLabel} {hp_currents} />
			<LoadTypeField {form} {load_type} {allow_three_phase} />
			<DwellingCircuitField {form} {load_type} />
			{#if !is_motor}
				<Field of={form} path={['continuous']}>
					{#snippet children(field)}
						<div class="flex min-w-0 flex-col gap-2">
							<Label class={cn(field.errors && 'text-destructive')}>Continuous</Label>
							<!-- PEC 2017 Article 1.1 ("Continuous Load" defined there): 3 hours or more, a fact of the site, so presets leave it editable. -->
							<div class="flex h-9 items-center">
								<Checkbox
									checked={is_heating || (field.input ?? false)}
									disabled={is_heating}
									onCheckedChange={(v) => field.onInput(v)}
								/>
							</div>
							{#if is_heating}
								<p class="text-[0.8rem] text-muted-foreground">
									Fixed space heating is a continuous load (PEC 2017 4.24.1.3(B)): the breaker takes
									125% (2.10.2.3(A)) whatever this box says.
								</p>
							{:else}
								<p class="text-[0.8rem] text-muted-foreground">
									Runs 3 hours or more: the breaker takes 125% (PEC 2017 2.10.2.3(A)).
								</p>
							{/if}
							<FieldErrors errors={field.errors} />
						</div>
					{/snippet}
				</Field>
			{/if}
		</div>
		{#if is_general_lighting}
			<Field of={form} path={['occupancy']}>
				{#snippet children(field)}
					<div class="flex min-w-0 flex-col gap-2">
						<Label>Occupancy</Label>
						<Select.Root
							type="single"
							value={field.input ?? ''}
							onValueChange={(value) => field.onInput(value || undefined)}
							disabled={load_type === 'DEFAULT'}
						>
							<Select.Trigger class="w-full">
								<span class="min-w-0 flex-1 truncate text-left">
									{occupancies.find((option) => option.value === field.input)?.label ??
										'Not listed'}
								</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="">Not listed</Select.Item>
								{#each occupancies as option (option.value)}
									<Select.Item value={option.value}
										>{option.label}: {option.unit_load} VA/m²</Select.Item
									>
								{/each}
							</Select.Content>
						</Select.Root>
						<p class="text-[0.8rem] text-muted-foreground">
							Its PEC 2017 Table 2.20.2.3 unit load is the least this load may be (2.20.2.3).
						</p>
					</div>
				{/snippet}
			</Field>
		{/if}
		{#if !is_motor && !is_general_lighting}
			<Field of={form} path={['appliance']}>
				{#snippet children(field)}
					<div class="flex min-w-0 flex-col gap-2">
						<Label>Household appliance</Label>
						<Select.Root
							type="single"
							value={field.input ?? ''}
							onValueChange={(value) => field.onInput(value || undefined)}
							disabled={load_type === 'DEFAULT'}
						>
							<Select.Trigger class="w-full">
								<span class="min-w-0 flex-1 truncate text-left">
									{appliances.find((option) => option.value === field.input)?.label ?? 'None'}
								</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="">None</Select.Item>
								{#each appliances as option (option.value)}
									<Select.Item value={option.value}>{option.label}</Select.Item>
								{/each}
							</Select.Content>
						</Select.Root>
						<p class="text-[0.8rem] text-muted-foreground">
							Its feeder demand factor (PEC 2017 2.20.3.14-2.20.3.16); receptacles outside a
							dwelling take Table 2.20.3.5 on their own.
						</p>
					</div>
				{/snippet}
			</Field>
		{/if}
		{#if !is_general_lighting}
			<Field of={form} path={['equipment']}>
				{#snippet children(field)}
					<div class="flex min-w-0 flex-col gap-2">
						<Label>Equipment</Label>
						<Select.Root
							type="single"
							value={field.input ?? ''}
							onValueChange={(value) => field.onInput(value || undefined)}
						>
							<Select.Trigger class="w-full">
								<span class="min-w-0 flex-1 truncate text-left">
									{equipment_choices.find((option) => option.value === field.input)?.label ??
										'None'}
								</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="">None</Select.Item>
								{#each equipment_choices as option (option.value)}
									<Select.Item value={option.value}>{option.label}</Select.Item>
								{/each}
							</Select.Content>
						</Select.Root>
						<p class="text-[0.8rem] text-muted-foreground">
							Equipment its own PEC 2017 article sizes, not Article 4.30 or 2.10.
						</p>
					</div>
				{/snippet}
			</Field>
		{/if}
		{#if is_motor}
			<!-- PEC 2017 4.30.3.2(A)(1): the overload relay is sized on the nameplate, not the tables. -->
			<div class="grid gap-4 *:min-w-0 sm:grid-cols-2">
				<Field of={form} path={['nameplate_current']}>
					{#snippet children(field)}
						<div class="flex min-w-0 flex-col gap-2">
							<Label class={cn(field.errors && 'text-destructive')}>Nameplate current (A)</Label>
							<Input
								{...field.props}
								type="number"
								inputmode="decimal"
								step="any"
								min={0}
								value={field.input ?? ''}
								oninput={(e) => {
									const value = e.currentTarget.valueAsNumber;
									field.onInput(Number.isNaN(value) ? undefined : value);
								}}
								placeholder="Optional"
							/>
							<p class="text-[0.8rem] text-muted-foreground">
								Sizes the overload relay (PEC 2017 4.30.3.2(A)(1)).
							</p>
							<FieldErrors errors={field.errors} />
						</div>
					{/snippet}
				</Field>
				<Field of={form} path={['nameplate_marked']}>
					{#snippet children(field)}
						<div class="flex min-w-0 flex-col gap-2">
							<Label>Service factor 1.15+ or rise 40 °C or less</Label>
							<div class="flex h-9 items-center">
								<Checkbox
									checked={field.input ?? false}
									onCheckedChange={(v) => field.onInput(v)}
								/>
							</div>
							<p class="text-[0.8rem] text-muted-foreground">
								As marked on the nameplate: the relay may take 125%, else 115%.
							</p>
						</div>
					{/snippet}
				</Field>
				{#if is_three_phase_motor}
					<Field of={form} path={['motor_type']}>
						{#snippet children(field)}
							<div class="flex min-w-0 flex-col gap-2 sm:col-span-2">
								<Label>Motor type</Label>
								<Select.Root
									type="single"
									value={field.input ?? motor_types[0].value}
									onValueChange={(value) => field.onInput(value)}
								>
									<Select.Trigger class="w-full">
										{motor_types.find(
											(option) => option.value === (field.input ?? motor_types[0].value)
										)?.label}
									</Select.Trigger>
									<Select.Content>
										{#each motor_types as option (option.value)}
											<Select.Item value={option.value}>{option.label}</Select.Item>
										{/each}
									</Select.Content>
								</Select.Root>
								<p class="text-[0.8rem] text-muted-foreground">
									As marked on the nameplate: the inverse time breaker takes PEC 2017 Table
									4.30.4.2's percentage; design B, C and D may terminate at 75 °C
									(1.10.1.15(C)(1)(a)(4)).
								</p>
							</div>
						{/snippet}
					</Field>
				{/if}
				{#if is_low_speed_synchronous && !sync_pf_applies}
					<div class="flex min-w-0 flex-col gap-2 sm:col-span-2">
						<p class="text-[0.8rem] text-muted-foreground">
							PEC 2017 Table 4.30.14.4's synchronous column runs at 230 V (delta) in its 25-200 hp
							rows only: here the induction current stands, so no power factor is picked.
						</p>
					</div>
				{:else if sync_pf_applies}
					<Field of={form} path={['synchronous_power_factor']}>
						{#snippet children(field)}
							<div class="flex min-w-0 flex-col gap-2 sm:col-span-2">
								<Label>Power factor</Label>
								<Select.Root
									type="single"
									value={String(field.input ?? default_power_factor)}
									onValueChange={(value) => field.onInput(Number(value))}
								>
									<Select.Trigger class="w-full">
										{synchronous_power_factors.find(
											(option) => option.value === (field.input ?? default_power_factor)
										)?.label}
									</Select.Trigger>
									<Select.Content>
										{#each synchronous_power_factors as option (option.value)}
											<Select.Item value={String(option.value)}>{option.label}</Select.Item>
										{/each}
									</Select.Content>
								</Select.Root>
								<p class="text-[0.8rem] text-muted-foreground">
									As marked on the nameplate: a motor picked by horsepower takes PEC 2017 Table
									4.30.14.4's synchronous current at it (footnote 1).
								</p>
							</div>
						{/snippet}
					</Field>
				{/if}
			</div>
		{/if}
	</div>
{/snippet}
