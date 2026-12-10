<script lang="ts">
	// The codebook (SPEC §5): a tree of groups and codes. Clicking a code applies it to the
	// target; every action is in each node's menu, so all of it works from the keyboard;
	// dragging moves (onto a group: into it; between rows: to that place).
	import { Button } from "$lib/components/ui/button";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import type { WorkspaceState } from "../state.svelte";
	import ConfirmDialog from "./ConfirmDialog.svelte";
	import NodeDialog from "./NodeDialog.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	type Dialog =
		| { kind: "create"; nodeKind: "code" | "group"; parent: string | null }
		| { kind: "edit"; id: string }
		| { kind: "delete" | "merge" | "move"; id: string };
	let dialog = $state<Dialog | null>(null);
	let dragging = $state<string | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	/** What the last import did, until the next one. */
	let imported = $state("");
	let dropAt = $state<{ id: string; zone: "before" | "into" | "after" } | null>(null);

	const me = $derived(ws.app.coderId);
	const states = $derived(ws.codeStates());
	const siblings = (node: TreeNode) => ws.codebook.tree.filter((n) => n.parent === node.parent);

	function move(id: string, parent: string | null, before: string | null) {
		ws.run(() =>
			ws.app.execute({
				command: "move_node",
				id,
				parent: parent ?? undefined,
				before: before ?? undefined,
			}),
		);
	}

	function step(node: TreeNode, by: -1 | 1) {
		const list = siblings(node);
		const at = list.findIndex((n) => n.id === node.id);
		if (by === -1 && at > 0) move(node.id, node.parent, list[at - 1]?.id ?? null);
		if (by === 1 && at < list.length - 1) move(node.id, node.parent, list[at + 2]?.id ?? null);
	}

	function zone(e: DragEvent, node: TreeNode): "before" | "into" | "after" {
		const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
		const y = (e.clientY - box.top) / box.height;
		if (node.kind === "group" && y > 0.3 && y < 0.7) return "into";
		return y < 0.5 ? "before" : "after";
	}

	function drop(node: TreeNode) {
		const id = dragging;
		const at = dropAt;
		dragging = null;
		dropAt = null;
		if (!id || !at || id === node.id) return;
		if (at.zone === "into") move(id, node.id, null);
		else if (at.zone === "before") move(id, node.parent, node.id);
		else {
			const list = siblings(node).filter((n) => n.id !== id);
			const next = list[list.findIndex((n) => n.id === node.id) + 1];
			move(id, node.parent, next?.id ?? null);
		}
	}

	/** Codebook file size (FORMATS §1.6), checked here before reading the file. */
	const MAX_FILE_BYTES = 5 * 1024 * 1024;

	async function importFile(file: File) {
		imported = "";
		try {
			if (file.size > MAX_FILE_BYTES)
				throw new Error("it is larger than a codebook file can be (5 MB)");
			// Strict: replacing bad bytes would silently change names.
			const text = new TextDecoder("utf-8", { fatal: true }).decode(await file.arrayBuffer());
			const { affected } = ws.app.execute({ command: "import_codebook", file: text });
			ws.error = null;
			imported = `Added ${affected} ${affected === 1 ? "node" : "nodes"} from ${file.name}.`;
		} catch (e) {
			ws.error = `${file.name} was not imported: ${e instanceof Error ? e.message : String(e)}`;
		}
	}

	const countTitle = (n: TreeNode) =>
		Object.entries(n.counts)
			.map(([c, k]) => `${ws.nameOf(c)}: ${k}`)
			.join(", ") || "Not used yet";
</script>

<section class="flex h-full flex-col gap-2 overflow-y-auto p-3" aria-label="Codebook">
	<div class="flex items-center gap-2">
		<h2 class="font-semibold">Codebook</h2>
		<Button
			class="ml-auto"
			variant="outline"
			size="xs"
			onclick={() => (dialog = { kind: "create", nodeKind: "code", parent: null })}
			>+ Code</Button
		>
		<Button
			variant="outline"
			size="xs"
			onclick={() => (dialog = { kind: "create", nodeKind: "group", parent: null })}
			>+ Group</Button
		>
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button {...props} variant="ghost" size="icon-xs" aria-label="Codebook actions">⋯</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content>
				<DropdownMenu.Item onSelect={() => fileInput?.click()}>Import codebook…</DropdownMenu.Item>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
		<input
			bind:this={fileInput}
			id="codebook-file"
			type="file"
			accept=".json,application/json"
			class="hidden"
			aria-label="Codebook file"
			onchange={(e) => {
				const file = e.currentTarget.files?.[0];
				// Choosing the same file again must count as a change.
				e.currentTarget.value = "";
				if (file) void importFile(file);
			}}
		>
	</div>
	<p class="text-xs text-muted-foreground empty:hidden" role="status" data-testid="imported">
		{imported}
	</p>
	<ul role="tree" aria-label="Codes and groups" class="flex flex-col empty:hidden">
		{#each ws.codebook.tree as node (node.id)}
			{@const state = states.get(node.id)}
			<li
				role="treeitem"
				aria-level={node.depth + 1}
				aria-selected={state === "all"}
				data-testid="node"
				data-node={node.id}
				draggable="true"
				class="group/node flex items-center gap-1.5 rounded-md py-0.5 pr-1 hover:bg-accent
					{dropAt?.id === node.id && dropAt.zone === 'before' ? 'border-t-2 border-ring' : ''}
					{dropAt?.id === node.id && dropAt.zone === 'after' ? 'border-b-2 border-ring' : ''}
					{dropAt?.id === node.id && dropAt.zone === 'into' ? 'bg-accent ring-2 ring-ring' : ''}"
				style:padding-left={`${0.25 + node.depth * 1}rem`}
				ondragstart={(e) => {
					dragging = node.id;
					e.dataTransfer?.setData("text/plain", node.id);
				}}
				ondragover={(e) => {
					if (!dragging || dragging === node.id) return;
					e.preventDefault();
					dropAt = { id: node.id, zone: zone(e, node) };
				}}
				ondragleave={() => (dropAt = dropAt?.id === node.id ? null : dropAt)}
				ondrop={(e) => {
					e.preventDefault();
					drop(node);
				}}
				ondragend={() => {
					dragging = null;
					dropAt = null;
				}}
			>
				<span
					class="size-3 shrink-0 rounded-full border"
					style:background-color={node.color ?? "transparent"}
					aria-hidden="true"
				></span>
				{#if node.kind === "code"}
					<button
						type="button"
						class="min-w-0 flex-1 truncate text-left text-sm"
						data-testid="apply-code"
						onclick={() => ws.toggleCode(node.id)}
						aria-label={`${node.name}${state === "all" ? " (applied)" : state === "some" ? " (on some)" : ""}`}
					>
						{node.name}
					</button>
				{:else}
					<span class="min-w-0 flex-1 truncate text-sm font-medium">{node.name}</span>
				{/if}
				{#if state}
					<span class="text-xs" aria-hidden="true">{state === "all" ? "✓" : "–"}</span>
				{/if}
				{#if node.duplicate_name}
					<span
						class="text-xs text-amber-700 dark:text-amber-400"
						title="Another node has this name"
						>duplicate</span
					>
				{/if}
				{#if node.unknown}
					<span
						class="text-xs text-amber-700 dark:text-amber-400"
						title="Used, but defined in no available coder file"
						>unknown</span
					>
				{/if}
				{#if node.cycle_cancelled}
					<span
						class="text-xs text-amber-700 dark:text-amber-400"
						title="Two people moved groups into each other; this move was undone. Moving it anywhere clears this."
						>moved back</span
					>
				{/if}
				{#if node.missing_parent}
					<span
						class="text-xs text-amber-700 dark:text-amber-400"
						title="Its group is defined in no available coder file"
						>no group</span
					>
				{/if}
				<span
					class="text-xs text-muted-foreground tabular-nums"
					title={countTitle(node)}
					data-testid="count"
					>{node.counts[me] ?? 0}</span
				>
				{#if node.kind === "group"}
					<DropdownMenu.Root>
						<DropdownMenu.Trigger>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon-xs"
									aria-label={`Add inside ${node.name}`}
									>+</Button
								>
							{/snippet}
						</DropdownMenu.Trigger>
						<DropdownMenu.Content>
							<DropdownMenu.Item
								onSelect={() => (dialog = { kind: "create", nodeKind: "code", parent: node.id })}
								>Code…</DropdownMenu.Item
							>
							<DropdownMenu.Item
								onSelect={() => (dialog = { kind: "create", nodeKind: "group", parent: node.id })}
								>Group…</DropdownMenu.Item
							>
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				{/if}
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<Button
								{...props}
								variant="ghost"
								size="icon-xs"
								aria-label={`Actions for ${node.name}`}
								>⋯</Button
							>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content>
						<DropdownMenu.Item onSelect={() => (dialog = { kind: "edit", id: node.id })}
							>Edit…</DropdownMenu.Item
						>
						<DropdownMenu.Separator />
						<DropdownMenu.Item onSelect={() => step(node, -1)}>Move up</DropdownMenu.Item>
						<DropdownMenu.Item onSelect={() => step(node, 1)}>Move down</DropdownMenu.Item>
						<DropdownMenu.Item onSelect={() => (dialog = { kind: "move", id: node.id })}
							>Move to…</DropdownMenu.Item
						>
						{#if node.kind === "code"}
							<DropdownMenu.Item onSelect={() => (dialog = { kind: "merge", id: node.id })}
								>Merge into…</DropdownMenu.Item
							>
						{/if}
						<DropdownMenu.Separator />
						<DropdownMenu.Item onSelect={() => (dialog = { kind: "delete", id: node.id })}
							>Delete…</DropdownMenu.Item
						>
					</DropdownMenu.Content>
				</DropdownMenu.Root>
			</li>
		{/each}
	</ul>
	{#if ws.codebook.tree.length === 0}
		<p class="text-sm text-muted-foreground">No codes yet. Add one with "+ Code".</p>
	{/if}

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
							onclick={() => ws.run(() => ws.app.execute({ command: "unmerge_code", id: entry.code.id }))}
							>Unmerge</Button
						>
					</li>
				{/each}
			</ul>
		</details>
	{/if}
</section>

{#if dialog?.kind === "create" || dialog?.kind === "edit"}
	<NodeDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{:else if dialog}
	<ConfirmDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{/if}
