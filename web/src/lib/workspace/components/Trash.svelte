<script lang="ts">
	// Deleted and merged nodes of the codebook, each with its way back (SPEC §5.2).
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const locked = $derived(ws.codebook.locked);
</script>

{#if ws.codebook.trash.length > 0 || ws.codebook.merged.length > 0}
	<details class="mt-2 text-sm" data-testid="trash">
		<summary class="cursor-pointer font-medium">
			Deleted / merged ({ws.codebook.trash.length + ws.codebook.merged.length})
		</summary>
		<ul class="mt-2 flex flex-col gap-1.5">
			{#each ws.codebook.trash as entry (`${entry.stamp}-${entry.by}`)}
				<li class="flex items-center gap-2">
					<span class="flex-1 truncate">
						{entry.top.map((n) => n.name).join(", ")}
						{entry.nodes > entry.top.length ? ` and ${entry.nodes - entry.top.length} more` : ""}
						<span class="block text-xs text-muted-foreground"
							>deleted by {ws.nameOf(entry.by)}, {new Date(entry.stamp).toLocaleString()}</span
						>
					</span>
					<Button
						variant="outline"
						size="xs"
						disabled={locked}
						onclick={() => ws.run(() => ws.app.execute({ command: "restore_node", id: entry.top[0]?.id ?? "" }))}
						>Restore</Button
					>
				</li>
			{/each}
			{#each ws.codebook.merged as entry (entry.code.id)}
				<li class="flex items-center gap-2">
					<span class="flex-1 truncate">{entry.code.name} → {entry.into.name}</span>
					<Button
						variant="outline"
						size="xs"
						disabled={locked}
						onclick={() => ws.run(() => ws.app.execute({ command: "unmerge_code", id: entry.code.id }))}
						>Unmerge</Button
					>
				</li>
			{/each}
		</ul>
	</details>
{/if}
