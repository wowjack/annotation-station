<script lang="ts">
	// Changing what the columns are for, for everybody (SPEC §6.1).
	import { untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import * as Sheet from "$lib/components/ui/sheet";
	import type { Setup } from "$lib/core/types/Setup";
	import type { WorkspaceState } from "../state.svelte";
	import SetupForm from "./SetupForm.svelte";

	let { ws, onClose }: { ws: WorkspaceState; onClose: () => void } = $props();

	// The draft starts from the setup as it is when the editor opens.
	let draft = $state<Setup>(untrack(() => $state.snapshot(ws.setup) as Setup));
	let error = $state<string | null>(null);

	function save() {
		try {
			const setup = $state.snapshot(draft) as Setup;
			ws.stay(() => ws.app.execute({ command: "put_setup", setup }));
			onClose();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		}
	}
</script>

<Sheet.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Sheet.Content side="right" class="w-full overflow-y-auto sm:max-w-xl">
		<Sheet.Header>
			<Sheet.Title>What the columns are for</Sheet.Title>
			<Sheet.Description>This is shared: saving changes it for everyone.</Sheet.Description>
		</Sheet.Header>
		<div class="flex flex-col gap-5 px-4 pb-4 text-sm">
			<SetupForm
				bind:setup={draft}
				fields={ws.info.fields}
				codebooks={ws.books.filter((b) => !b.unknown)}
			/>
			{#if error}
				<p class="text-destructive" role="alert">{error}</p>
			{/if}
			<div class="flex gap-2">
				<Button onclick={save}>Save</Button>
				<Button variant="ghost" onclick={onClose}>Cancel</Button>
			</div>
		</div>
	</Sheet.Content>
</Sheet.Root>
