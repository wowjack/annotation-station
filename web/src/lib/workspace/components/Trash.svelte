<script lang="ts">
	// Deleted and merged nodes of the codebook, each with its way back (SPEC §5.2) and what was
	// said about it (§5.8).
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";
	import CommentCount from "./CommentCount.svelte";

	let { ws, onDiscuss }: { ws: WorkspaceState; onDiscuss: (node: string) => void } = $props();

	const locked = $derived(ws.codebook.locked);
</script>

{#if ws.codebook.trash.length > 0 || ws.codebook.merged.length > 0}
	<details class="mt-2 text-sm" data-testid="trash">
		<summary class="cursor-pointer font-medium">
			Deleted / merged ({ws.codebook.trash.length + ws.codebook.merged.length})
		</summary>
		<ul class="mt-2 flex flex-col gap-1.5">
			{#each ws.codebook.trash as entry (entry.node.id)}
				<li class="flex items-center gap-2" data-node={entry.node.id}>
					<span class="flex-1 truncate">
						{entry.node.name}
						{entry.others > 0 ? ` and ${entry.others} more` : ""}
						<span class="block text-xs text-muted-foreground"
							>deleted by {ws.nameOf(entry.by)}, {new Date(entry.stamp).toLocaleString()}</span
						>
					</span>
					<CommentCount
						comments={entry.comments}
						name={entry.node.name}
						onclick={() => onDiscuss(entry.node.id)}
					/>
					<Button
						variant="outline"
						size="xs"
						disabled={locked}
						onclick={() => ws.run(() => ws.app.execute({ command: "restore_node", id: entry.node.id }))}
						>Restore</Button
					>
				</li>
			{/each}
			{#each ws.codebook.merged as entry (entry.node.id)}
				<li class="flex items-center gap-2" data-node={entry.node.id}>
					<span class="flex-1 truncate">{entry.node.name} → {entry.into.name}</span>
					<CommentCount
						comments={entry.comments}
						name={entry.node.name}
						onclick={() => onDiscuss(entry.node.id)}
					/>
					<Button
						variant="outline"
						size="xs"
						disabled={locked}
						onclick={() => ws.run(() => ws.app.execute({ command: "unmerge_node", id: entry.node.id }))}
						>Unmerge</Button
					>
				</li>
			{/each}
		</ul>
	</details>
{/if}
