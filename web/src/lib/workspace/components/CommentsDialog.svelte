<script lang="ts">
	// The comments and flags of one unit, where a table has no room for them (SPEC §4.1, §7.1).
	import * as Dialog from "$lib/components/ui/dialog";
	import type { PageUnit } from "$lib/core/types";
	import { commentBox } from "../comments";
	import type { WorkspaceState } from "../state.svelte";
	import Coding from "./Coding.svelte";
	import Refusal from "./Refusal.svelte";

	let {
		ws,
		unit,
		onClose,
		onCompare,
	}: {
		ws: WorkspaceState;
		/** The unit, or `null` while this is closed. */
		unit: PageUnit | null;
		onClose: () => void;
		/** Not from where one compares. */
		onCompare?: (unit: string) => void;
	} = $props();
</script>

<Dialog.Root
	open={unit !== null}
	onOpenChange={(open) => {
		if (!open) onClose();
	}}
>
	<Dialog.Content
		onOpenAutoFocus={(e) => {
			// One opens this to write a comment: start there, not on the first button.
			e.preventDefault();
			if (unit) document.getElementById(commentBox({ kind: "unit", unit: unit.id }))?.focus();
		}}
	>
		<Dialog.Header><Dialog.Title>Comments and flag</Dialog.Title></Dialog.Header>
		{#if unit}
			<Refusal {ws} />
			<Coding {ws} {unit} {onCompare} />
		{/if}
	</Dialog.Content>
</Dialog.Root>
