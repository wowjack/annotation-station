<script lang="ts">
	// Changing what the columns are for, for everybody (SPEC §6.1).
	import { untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import * as Sheet from "$lib/components/ui/sheet";
	import type { Setup } from "$lib/core/types/Setup";
	import { messageOf } from "$lib/errors";
	import type { WorkspaceState } from "../state.svelte";
	import SetupForm from "./SetupForm.svelte";

	let { ws, onClose }: { ws: WorkspaceState; onClose: () => void } = $props();

	// The draft starts from the setup as it is when the editor opens.
	let draft = $state<Setup>(untrack(() => $state.snapshot(ws.setup) as Setup));
	let error = $state<string | null>(null);

	/** The filters everybody starts with, in words (SPEC §4.9). */
	const starting = $derived.by(() => {
		const filters = draft.filters ?? [];
		if (filters.length === 0) return "None: everybody starts with every unit.";
		try {
			const view = { ...ws.walk.everything, filters: $state.snapshot(filters) };
			return `Units where: ${ws.app.query({ query: "page", view, page: 0 }).filters.join("; ")}`;
		} catch (e) {
			return messageOf(e);
		}
	});

	function save() {
		try {
			const setup = $state.snapshot(draft) as Setup;
			ws.walk.stay(() => ws.app.execute({ command: "put_setup", setup }));
			onClose();
		} catch (e) {
			error = messageOf(e);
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
				codebooks={ws.books.filter((b) => ws.offered.includes(b) || b.id === draft.codes?.codebook)}
			/>
			<section class="flex flex-col gap-1.5" aria-labelledby="starting-filters-label">
				<span id="starting-filters-label" class="font-medium">Filters everybody starts with</span>
				<p data-testid="starting-filters">{starting}</p>
				<div class="flex flex-wrap gap-2">
					<Button
						variant="outline"
						size="xs"
						disabled={ws.walk.filters.length === 0}
						onclick={() => (draft.filters = $state.snapshot(ws.walk.filters))}
						>Use the filters I have now</Button
					>
					<Button
						variant="ghost"
						size="xs"
						disabled={(draft.filters ?? []).length === 0}
						onclick={() => (draft.filters = [])}
						>None</Button
					>
				</div>
			</section>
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
