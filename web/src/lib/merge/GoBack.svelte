<script lang="ts">
	// Asks before the project is put back to an earlier state (SPEC §3.10).
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { moment } from "$lib/text";

	let {
		to = $bindable(),
		onReturn,
	}: {
		/** When the state was kept that may be gone back to; `null` while nothing is asked. */
		to: number | null;
		onReturn: (at: number) => void;
	} = $props();

	function goBack() {
		const at = to;
		to = null;
		if (at !== null) onReturn(at);
	}
</script>

<Dialog.Root
	open={to !== null}
	onOpenChange={(open) => {
		if (!open) to = null;
	}}
>
	<Dialog.Content>
		{#if to !== null}
			<Dialog.Header>
				<Dialog.Title>Go back to {moment(to)}?</Dialog.Title>
				<Dialog.Description>
					Everything that was done in this project since then is gone from it, also what you coded.
					The project as it is now is kept among the earlier states, so you can undo this too.
				</Dialog.Description>
			</Dialog.Header>
			<div class="flex gap-2">
				<Button onclick={goBack}>Go back</Button>
				<Button variant="ghost" onclick={() => (to = null)}>Cancel</Button>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
