<script lang="ts">
	// One row of the side-by-side codebook (SPEC §5.6): a circle for every coder who applied
	// the code to the current unit, and nothing for the others.
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import { solid } from "../colors";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, node }: { ws: WorkspaceState; node: TreeNode } = $props();

	const who = $derived(ws.appliedBy.get(node.id) ?? []);
</script>

{#each ws.columns as coder (coder.id)}
	<span
		class="flex w-5 shrink-0 items-center justify-center"
		data-testid="side-cell"
		data-coder={coder.id}
	>
		{#if who.includes(coder.id)}
			<span
				class="size-3.5 shrink-0 rounded-full"
				style={solid(node.color)}
				role="img"
				aria-label={`Applied by ${coder.name}`}
				title={coder.name}
			></span>
		{/if}
	</span>
{/each}
