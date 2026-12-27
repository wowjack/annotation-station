<script lang="ts">
	// One row of the side-by-side codebook (SPEC §5.6): a circle for every coder who applied
	// the code to the current unit, and nothing for the others.
	import { solid } from "../colors";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		who,
		color,
	}: {
		ws: WorkspaceState;
		/** The columns with a circle. */
		who: string[];
		color: string | null;
	} = $props();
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
				style={solid(color)}
				role="img"
				aria-label={`Applied by ${coder.name}`}
				title={coder.name}
			></span>
		{/if}
	</span>
{/each}
