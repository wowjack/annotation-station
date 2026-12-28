<script lang="ts">
	// What a field is called. One that shows the changes since the unit before has the choice
	// beside it to see the full code instead, on every unit (SPEC §6.4).
	import { Button } from "$lib/components/ui/button";
	import type { ShownField } from "$lib/core/types";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, shown }: { ws: WorkspaceState; shown: ShownField } = $props();

	const choices = [
		{ label: "Changes", full: false },
		{ label: "Full code", full: true },
	];
</script>

{shown.field}
{#if shown.renderer === "diff-prev"}
	<span
		class="my-1 ml-1 inline-flex gap-1"
		role="group"
		aria-label={`What to show of ${shown.field}`}
	>
		{#each choices as { label, full } (label)}
			<Button
				variant={ws.fullCode === full ? "secondary" : "ghost"}
				size="xs"
				aria-pressed={ws.fullCode === full}
				title="Switch between the two with d"
				onclick={() => (ws.fullCode = full)}
				>{label}</Button
			>
		{/each}
	</span>
{/if}
