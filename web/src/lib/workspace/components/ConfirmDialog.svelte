<script lang="ts">
	// Delete, merge or move a node, after saying what it touches (SPEC §5.2).
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Label } from "$lib/components/ui/label";
	import type { WorkspaceState } from "../state.svelte";

	type Mode = { kind: "delete" | "merge" | "move"; id: string };
	let { ws, mode, onClose }: { ws: WorkspaceState; mode: Mode; onClose: () => void } = $props();

	const node = $derived(ws.nodes.get(mode.id));
	let target = $state("");

	const impact = $derived.by(() => {
		try {
			return ws.app.query({ query: "impact", id: mode.id });
		} catch {
			return null;
		}
	});

	/** Nodes beneath this one in the displayed tree (not valid destinations for a move). */
	const beneath = $derived.by(() => {
		const out = new Set<string>([mode.id]);
		for (const n of ws.codebook.tree) if (n.parent && out.has(n.parent)) out.add(n.id);
		return out;
	});
	const choices = $derived(
		mode.kind === "merge"
			? ws.codebook.tree.filter((n) => n.kind === "code" && n.id !== mode.id)
			: ws.codebook.tree.filter((n) => n.kind === "group" && !beneath.has(n.id)),
	);
	const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
	const selectClass = "h-8 w-full rounded-lg border border-input bg-transparent px-2.5 text-sm";

	function confirm() {
		const ok = ws.run(() => {
			if (mode.kind === "delete") ws.app.execute({ command: "delete_node", id: mode.id });
			else if (mode.kind === "merge")
				ws.app.execute({ command: "merge_code", from: mode.id, into: target });
			else ws.app.execute({ command: "move_node", id: mode.id, parent: target || undefined });
		});
		if (ok) onClose();
	}
</script>

<Dialog.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>
				{mode.kind === "delete" ? "Delete" : mode.kind === "merge" ? "Merge" : "Move"}
				"{node?.name ?? ""}"
			</Dialog.Title>
			<Dialog.Description>
				{#if mode.kind === "delete" && impact}
					{node?.kind === "group"
						? `This removes the group and the ${count(impact.codes, "code")} beneath it`
						: "This removes the code"}, and hides {count(impact.codings, "coding")} across all
					coders{impact.consensus > 0
						? ` and ${count(impact.consensus, "consensus entry", "consensus entries")}`
						: ""}. You can restore it all from "Deleted / merged".
				{:else if mode.kind === "merge" && impact}
					This code has {count(impact.codings, "coding")} across all coders. They will all count as
					the code you choose. You can unmerge it later.
				{:else if mode.kind === "move"}
					It goes at the end of the group you choose.
				{/if}
			</Dialog.Description>
		</Dialog.Header>
		{#if mode.kind !== "delete"}
			<div class="flex flex-col gap-1.5">
				<Label for="node-target">{mode.kind === "merge" ? "Merge into" : "Move into"}</Label>
				<select id="node-target" class={selectClass} bind:value={target}>
					{#if mode.kind === "move"}
						<option value="">Top level</option>
					{:else}
						<option value="" disabled>Choose a code</option>
					{/if}
					{#each choices as choice (choice.id)}
						<option value={choice.id}>{"  ".repeat(choice.depth)}{choice.name}</option>
					{/each}
				</select>
			</div>
		{/if}
		<div class="flex gap-2">
			<Button
				variant={mode.kind === "delete" ? "destructive" : "default"}
				onclick={confirm}
				disabled={mode.kind === "merge" && target === ""}
				>{mode.kind === "delete" ? "Delete" : mode.kind === "merge" ? "Merge" : "Move"}</Button
			>
			<Button variant="ghost" onclick={onClose}>Cancel</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
