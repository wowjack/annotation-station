<script lang="ts">
	// A code or group as it comes out of the merge.
	import type { Chip } from "$lib/core/types/Chip";
	import CodeChip from "$lib/workspace/components/CodeChip.svelte";

	let { node }: { node: Chip } = $props();
</script>

<span
	class={["inline-flex max-w-full", node.gone && "line-through"]}
	title={node.gone ? "Deleted or left out" : undefined}
	><CodeChip name={node.name} color={node.color} /></span
>
{#if node.gone}
	<span class="sr-only">(deleted or left out)</span>
{/if}
