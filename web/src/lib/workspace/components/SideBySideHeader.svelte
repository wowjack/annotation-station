<script lang="ts">
	// The column headings of the side-by-side codebook (SPEC §5.6): a column per coder, how
	// many agree, and the consensus. Widths match SideBySideCells.
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const unit = $derived(ws.currentUnit);
	const me = $derived(ws.app.coderId);

	function use(coder: string) {
		if (!unit) return;
		const units = [unit.id];
		ws.run(() => ws.app.execute({ command: "accept_coder", units, coder }));
	}

	function clear() {
		if (!unit) return;
		const units = [unit.id];
		ws.run(() => ws.app.execute({ command: "set_consensus", units, codes: [] }));
	}
</script>

<div
	class="sticky top-0 z-10 flex min-w-max items-end gap-1 border-b bg-background pb-1 text-xs"
	data-testid="side-by-side"
>
	<span class="w-0 min-w-36 flex-1 font-medium">Code</span>
	{#each ws.columns as coder (coder.id)}
		<span class="flex w-16 shrink-0 flex-col items-center gap-0.5" data-testid="side-column">
			<span class="max-w-full truncate font-medium" title={coder.name}
				>{coder.id === me ? "You" : coder.name}</span
			>
			<Button
				variant="outline"
				size="xs"
				disabled={!unit?.codes[coder.id]}
				title={`Make ${coder.id === me ? "your" : `${coder.name}'s`} codes the consensus of this unit`}
				aria-label={`Use ${coder.name}'s codes as the consensus`}
				onclick={() => use(coder.id)}
				>Use</Button
			>
		</span>
	{/each}
	<span class="w-10 shrink-0 text-center font-medium">Agree</span>
	<span class="flex w-18 shrink-0 flex-col items-center gap-0.5">
		<span class="font-medium" title={unit?.consensus ? ws.setBy(unit.consensus) : undefined}
			>Consensus</span
		>
		<Button
			variant="outline"
			size="xs"
			disabled={!unit?.consensus}
			aria-label="Clear the consensus of this unit"
			onclick={clear}
			>Clear</Button
		>
	</span>
</div>
