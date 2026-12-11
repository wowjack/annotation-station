<script lang="ts">
	// One code's cells in the side-by-side codebook (SPEC §5.6): who applied it to the
	// current unit, how many of those who coded the unit agree, and whether it is in the
	// consensus, which is changed here by clicking.
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import { pale, solid } from "../colors";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, node }: { ws: WorkspaceState; node: TreeNode } = $props();

	const unit = $derived(ws.currentUnit);
	const me = $derived(ws.app.coderId);
	const who = $derived(ws.comparison.by.get(node.id) ?? []);
	const of = $derived(ws.comparison.coders.length);
	const consensus = $derived(unit?.consensus?.codes ?? []);
	const inConsensus = $derived(consensus.includes(node.id));

	function toggle() {
		if (!unit) return;
		const units = [unit.id];
		const codes = inConsensus ? consensus.filter((c) => c !== node.id) : [...consensus, node.id];
		ws.run(() => ws.app.execute({ command: "set_consensus", units, codes }));
	}
</script>

{#each ws.columns as coder (coder.id)}
	{@const applied = who.includes(coder.id)}
	<span
		class="flex h-6 w-16 shrink-0 items-center justify-center rounded-sm border text-xs
			{applied ? '' : 'border-dashed opacity-50'}"
		style={applied ? (coder.id === me ? solid(node.color) : pale(node.color)) : undefined}
		data-testid="side-cell"
		data-coder={coder.id}
		data-applied={applied}
	>
		{#if applied}
			<span role="img" aria-label={`Applied by ${coder.name}`}>✓</span>
		{/if}
	</span>
{/each}
<span
	class="flex h-6 w-12 shrink-0 items-center justify-center rounded-sm text-xs tabular-nums
		{of < 2 || who.length === 0 ? '' : who.length === of ? 'bg-emerald-500/15' : 'bg-amber-500/30 font-semibold'}"
	data-testid="agree"
	title={of >= 2 && who.length > 0
		? `Applied by ${who.length} of the ${of} who coded this unit: ${who.map((c) => ws.nameOf(c)).join(", ")}`
		: undefined}
>
	{#if of >= 2 && who.length > 0}
		{who.length}/{of}
	{/if}
</span>
<button
	type="button"
	class="h-6 w-18 shrink-0 rounded-sm border text-xs disabled:opacity-50 {inConsensus ? '' : 'border-dashed hover:bg-accent'}"
	style={inConsensus ? solid(node.color) : undefined}
	aria-pressed={inConsensus}
	aria-label={`${node.name} in the consensus`}
	disabled={!unit}
	onclick={toggle}
	data-testid="side-consensus"
>
	{inConsensus ? "✓" : ""}
</button>
