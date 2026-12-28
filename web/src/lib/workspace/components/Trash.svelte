<script lang="ts">
	// Deleted and merged nodes of the codebook, each with its way back (SPEC §5.2) and what was
	// said about it (§5.8).
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";
	import CommentCount from "./CommentCount.svelte";

	let { ws, onDiscuss }: { ws: WorkspaceState; onDiscuss: (node: string) => void } = $props();
</script>

{#snippet row(
	{ node, comments }: { node: { id: string; name: string }; comments: number },
	back: string,
	command: "restore_node" | "unmerge_node",
	text: string,
	deleted: { by: string; stamp: number } | null = null,
)}
	<li class="flex items-center gap-2" data-node={node.id}>
		<span class="flex-1 truncate">
			{text}
			{#if deleted}
				<span class="block text-xs text-muted-foreground"
					>deleted by {ws.nameOf(deleted.by)}, {new Date(deleted.stamp).toLocaleString()}</span
				>
			{/if}
		</span>
		<CommentCount {comments} name={node.name} onclick={() => onDiscuss(node.id)} />
		<Button
			variant="outline"
			size="xs"
			disabled={ws.codebook.locked}
			onclick={() => ws.execute({ command, id: node.id })}
			>{back}</Button
		>
	</li>
{/snippet}

{#if ws.codebook.trash.length > 0 || ws.codebook.merged.length > 0}
	<details class="mt-2 text-sm" data-testid="trash">
		<summary class="cursor-pointer font-medium">
			Deleted / merged ({ws.codebook.trash.length + ws.codebook.merged.length})
		</summary>
		<ul class="mt-2 flex flex-col gap-1.5">
			{#each ws.codebook.trash as entry (entry.node.id)}
				{@render row(entry, "Restore", "restore_node", `${entry.node.name}${entry.others > 0 ? ` and ${entry.others} more` : ""}`, entry)}
			{/each}
			{#each ws.codebook.merged as entry (entry.node.id)}
				{@render row(entry, "Unmerge", "unmerge_node", `${entry.node.name} → ${entry.into.name}`)}
			{/each}
		</ul>
	</details>
{/if}
