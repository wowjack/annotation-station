<script lang="ts">
	// What a code or group means, beside the codebook while its row is pointed at or focused
	// (SPEC §5.4). The pointer can move onto it; Esc hides it.
	import type { TreeNode } from "$lib/core/types/TreeNode";

	let {
		node,
		row,
		onEnter,
		onLeave,
	}: {
		node: TreeNode;
		/** Where the row and the panel's left edge are in the window. */
		row: { top: number; left: number };
		onEnter: () => void;
		onLeave: () => void;
	} = $props();

	const WIDTH = 340;
	const GAP = 8;
	let height = $state(0);
	let windowHeight = $state(0);
	const top = $derived(Math.max(GAP, Math.min(row.top, windowHeight - height - GAP)));
	const left = $derived(Math.max(GAP, row.left - WIDTH - GAP));
</script>

<svelte:window bind:innerHeight={windowHeight} />

<div
	id="code-description"
	role="tooltip"
	class="fixed z-40 flex max-h-[80vh] flex-col gap-1 overflow-y-auto rounded-lg border bg-popover p-3 text-sm text-popover-foreground shadow-lg"
	style:width={`${WIDTH}px`}
	style:top={`${top}px`}
	style:left={`${left}px`}
	bind:offsetHeight={height}
	onpointerenter={onEnter}
	onpointerleave={onLeave}
>
	<span class="flex items-center gap-1.5 font-medium">
		<span
			class="size-3 shrink-0 rounded-full border"
			style:background-color={node.color ?? "transparent"}
			aria-hidden="true"
		></span>
		<span class="min-w-0 break-words">{node.name}</span>
	</span>
	<p class="break-words whitespace-pre-line">{node.description}</p>
</div>
