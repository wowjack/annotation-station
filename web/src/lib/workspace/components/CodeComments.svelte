<script lang="ts">
	// What was said about a code or group (SPEC §5.8), below the codebook and beside the units. It
	// is open for as long as the codebook lists the node, be it deleted or merged into another.
	import X from "@lucide/svelte/icons/x";
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";
	import CodeChip from "./CodeChip.svelte";
	import Comments from "./Comments.svelte";

	let { ws, onClose }: { ws: WorkspaceState; onClose: () => void } = $props();

	const info = $derived.by(() => {
		const id = ws.commentNode;
		const { trash, merged } = ws.codebook;
		if (id === null) return null;
		const listed = ws.nodes.has(id) || [...trash, ...merged].some((e) => e.node.id === id);
		return listed ? ws.app.query({ query: "node_comments", id }) : null;
	});
	const description = $derived(info ? ws.nodes.get(info.node.id)?.description : undefined);
</script>

{#if info}
	<section
		class="flex max-h-1/2 flex-col gap-2 border-t pt-2"
		aria-labelledby="code-comments"
		data-testid="code-comments"
	>
		<div class="flex items-center gap-1.5">
			<h3 id="code-comments" class="flex min-w-0 flex-1 items-center gap-1.5 text-sm font-medium">
				<span class="shrink-0">Comments on</span>
				<CodeChip name={info.node.name} color={info.color} />
			</h3>
			<Button variant="ghost" size="icon-xs" aria-label="Close the comments" onclick={onClose}
				><X /></Button
			>
		</div>
		<div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-0.5">
			{#if description}
				<p class="text-sm break-words whitespace-pre-line text-muted-foreground">{description}</p>
			{/if}
			{#key info.node.id}
				<Comments {ws} on={{ kind: "node", node: info.node.id }} comments={info.comments} />
			{/key}
		</div>
	</section>
{/if}
