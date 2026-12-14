<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { setUndoRedoState } from '#lib/hooks/undo-redo.svelte.js';
	import { setCollapsiblesState } from '#lib/hooks/node-collapsibles.svelte.js';
	import GenericPhaseMainLoadForm from './generic-phase-main-load-form.svelte';
	import type { Node } from '#lib/types/db.js';

	setUndoRedoState();
	setCollapsiblesState();

	// An upgraded v1 motor load: no `continuous` key, which the engine reads as continuous.
	const node_to_edit = {
		id: 'load-1',
		parent_id: 'panel-1',
		circuit_number: 1,
		length: 10,
		load_data: {
			load_description: '1 - Old motor',
			load_type: 'one_phase_motor_rated_current',
			quantity: 1,
			varies: '10',
			config_preference: 'CUSTOM'
		}
	} as unknown as Node;
</script>

<!-- The forms hoist their actions into the dialog footer, so they need a dialog. -->
<Dialog.Root open>
	<Dialog.Content>
		<GenericPhaseMainLoadForm
			action="edit"
			closeDialog={() => {}}
			{node_to_edit}
			panel_id_from_tree="panel-1"
			selected_parent_id="panel-1"
		/>
	</Dialog.Content>
</Dialog.Root>
