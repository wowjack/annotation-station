<script lang="ts">
	// Who the columns of the side-by-side codebook are (SPEC §5.6). The names stand upright, so
	// that a column is no wider than its circles. Widths match SideBySideCells.
	import type { WorkspaceState } from "../state.svelte";

	let { ws }: { ws: WorkspaceState } = $props();
</script>

<div
	class="sticky top-0 z-10 flex min-w-max items-end gap-1 border-b bg-background pb-1 text-xs"
	data-testid="side-by-side"
>
	<span class="w-0 min-w-36 flex-1"></span>
	{#each ws.columns as coder (coder.id)}
		<span class="flex w-5 shrink-0 justify-center" data-testid="side-column" title={coder.name}>
			<span class="max-h-28 rotate-180 truncate [writing-mode:vertical-rl]">{coder.name}</span>
		</span>
	{/each}
</div>
