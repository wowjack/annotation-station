<script lang="ts">
	// Codes in codebook order, as chips.
	import type { WorkspaceState } from "../state.svelte";
	import CodeChip from "./CodeChip.svelte";

	let {
		ws,
		codes,
		onRemove,
	}: { ws: WorkspaceState; codes: string[]; onRemove?: (code: string) => void } = $props();

	const ordered = $derived(
		[...codes].sort(
			(a, b) => (ws.nodes.get(a)?.index ?? Infinity) - (ws.nodes.get(b)?.index ?? Infinity),
		),
	);
</script>

<span class="inline-flex flex-wrap gap-1">
	{#each ordered as code (code)}
		{@const node = ws.nodes.get(code)}
		<CodeChip
			name={node?.name ?? code}
			color={node?.color ?? null}
			onRemove={onRemove ? () => onRemove(code) : undefined}
		/>
	{/each}
</span>
