<script lang="ts">
	// My flag on a unit, and who else flagged it (SPEC §4.2).
	import { Button } from "$lib/components/ui/button";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();

	const me = $derived(ws.app.coderId);
	const flagged = $derived(unit.discuss.includes(me));
	const others = $derived(unit.discuss.filter((c) => c !== me));
</script>

<div class="flex flex-wrap items-center justify-center gap-2 text-sm">
	<Button
		variant={flagged ? "default" : "outline"}
		size="sm"
		aria-pressed={flagged}
		onclick={() => ws.run(() => ws.app.execute({ command: "set_discuss", unit: unit.id, on: !flagged }))}
		>Flag</Button
	>
	{#if others.length > 0}
		<span class="text-xs text-muted-foreground" data-testid="other-flags"
			>Flagged by {others.map((c) => ws.nameOf(c)).join(", ")}</span
		>
	{/if}
</div>
