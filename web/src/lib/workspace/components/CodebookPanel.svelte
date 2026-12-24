<script lang="ts">
	// The codebook (SPEC §5): a tree of groups and codes. Clicking a code applies it to the
	// target; every action is in each node's menu, so all of it works from the keyboard;
	// dragging moves (onto a group: into it; between rows: to that place). What is on the
	// current unit is filled in: solid if I applied it, pale if only others did. Side by
	// side, every coder has a column.
	import { Button } from "$lib/components/ui/button";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import { messageOf } from "$lib/errors";
	import { count } from "$lib/text";
	import { pale, solid } from "../colors";
	import { CONSENSUS, type WorkspaceState } from "../state.svelte";
	import ConfirmDialog from "./ConfirmDialog.svelte";
	import Description from "./Description.svelte";
	import NodeDialog from "./NodeDialog.svelte";
	import SideBySideCells from "./SideBySideCells.svelte";
	import SideBySideHeader from "./SideBySideHeader.svelte";

	let { ws, onLeave }: { ws: WorkspaceState; onLeave: () => void } = $props();

	type Dialog =
		| { kind: "create"; nodeKind: "code" | "group"; parent: string | null }
		| { kind: "edit"; id: string }
		| { kind: "delete" | "merge" | "move"; id: string };
	let dialog = $state<Dialog | null>(null);
	/** How far in a row starts. Side by side, its name is that much narrower: the columns line up. */
	const indent = (node: TreeNode) => 0.25 + node.depth;

	let dragging = $state<string | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	/** What the last import did, until the next one. */
	let imported = $state("");
	let dropAt = $state<{ id: string; zone: "before" | "into" | "after" } | null>(null);

	const me = $derived(ws.app.coderId);
	const states = $derived(ws.codeStates());
	/** A locked codebook can be coded with, not changed (SPEC §5.7). */
	const locked = $derived(ws.codebook.locked);
	const otherCodebook = $derived(ws.walk.filters.some((f) => f.kind === "other_codebook"));
	/** The others who applied a code to the current unit (the consensus has a column of its own). */
	const others = (node: TreeNode) =>
		(ws.appliedBy.get(node.id) ?? [])
			.filter((c) => c !== me && c !== CONSENSUS)
			.map((c) => ws.nameOf(c));

	/** The node whose description is shown, and where its row is. */
	let described = $state<{ id: string; top: number; left: number } | null>(null);
	let describing: ReturnType<typeof setTimeout> | undefined;
	const describedNode = $derived(described && !dialog ? ws.nodes.get(described.id) : undefined);
	let panel = $state<HTMLElement | null>(null);

	/** Shortly after the pointer rests on a row, so that crossing the list shows nothing. */
	function describe(node: TreeNode, row: HTMLElement, wait = 150) {
		clearTimeout(describing);
		describing = setTimeout(() => {
			const left = panel?.getBoundingClientRect().left ?? 0;
			described = node.description
				? { id: node.id, top: row.getBoundingClientRect().top, left }
				: null;
		}, wait);
	}

	/** Not at once: the pointer may be on its way to the description. */
	function undescribe() {
		clearTimeout(describing);
		describing = setTimeout(() => (described = null), 100);
	}

	$effect(() => () => clearTimeout(describing));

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
			imported = `Added ${count(affected, "node")} from ${file.name}.`;
		} catch (e) {
			ws.error = `${file.name} was not imported: ${messageOf(e)}`;
		}
	}

	const countTitle = (n: TreeNode) =>
		Object.entries(n.counts)
			.map(([c, k]) => `${ws.nameOf(c)}: ${k}`)
			.join(", ") || "Not used yet";
</script>

<svelte:window
	onkeydown={(e) => {
		if (e.key === "Escape") described = null;
	}}
/>

<section class="flex h-full flex-col gap-2 p-3" aria-label="Codebook" bind:this={panel}>
	<div class="flex flex-wrap items-center gap-2">
		<h2 class="mr-auto flex min-w-0 items-center gap-1.5 font-semibold">
			<span class="truncate" data-testid="codebook-name">{ws.codebook.codebook.name}</span>
			{#if locked}
				<span
					class="rounded-sm border px-1 text-xs font-normal"
					title="Codes can be applied, but the codebook cannot be changed until it is unlocked (in Codebooks)."
					data-testid="locked"
					>Locked</span
				>
			{/if}
		</h2>
		{#if ws.coders.length > 1}
			<Button
				variant={ws.sideBySide ? "secondary" : "outline"}
				size="xs"
				aria-pressed={ws.sideBySide}
				onclick={() => (ws.sideBySide = !ws.sideBySide)}
				>Side by side</Button
			>
		{/if}
		{#if !locked}
			<Button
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
		{/if}
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button {...props} variant="ghost" size="icon-xs" aria-label="Codebook actions">⋯</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content>
				<DropdownMenu.Item disabled={locked} onSelect={() => fileInput?.click()}
					>Import codebook…</DropdownMenu.Item
				>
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
	{#if !ws.codebook.mine}
		<div class="rounded-lg border p-2 text-sm" role="status" data-testid="editing-other">
			<p>
				You are changing "{ws.codebook.codebook.name}". Codes are applied with the codebook you code
				with, so units show only codings made with this one.
			</p>
			<Button class="mt-1" variant="outline" size="xs" onclick={onLeave}
				>Back to your codebook</Button
			>
		</div>
	{:else}
		{#if ws.outdated?.codebook}
			{@const book = ws.outdated.codebook}
			<div
				class="rounded-lg border border-warning p-2 text-sm"
				data-testid="outdated"
				role="status"
			>
				<p>You coded this unit with "{book.name}". In "{ws.codebook.codebook.name}":</p>
				<ul class="my-1 pl-4">
					{#each ws.outdated.codes as code, i (i)}
						<li class="list-disc">
							{#if code.becomes}
								{code.name}
								{code.becomes.name === code.name ? "is there" : `is now ${code.becomes.name}`}
							{:else}
								{code.name}
								is not there and will be dropped
							{/if}
						</li>
					{/each}
				</ul>
				<Button
					variant="outline"
					size="xs"
					onclick={() =>
					ws.run(() =>
						ws.app.execute({
							command: "set_codes",
							units: [ws.currentUnit?.id ?? ""],
							add: [],
							remove: [],
						}),
					)}
					>Move to "{ws.codebook.codebook.name}"</Button
				>
			</div>
		{/if}
		{#if ws.info.outdated > 0 && !otherCodebook}
			<p class="text-xs" role="status" data-testid="outdated-count">
				{ws.info.outdated === 1
				? "1 of your codings made with another codebook waits for review."
				: `${ws.info.outdated} of your codings made with another codebook wait for review.`}
				<Button
					variant="outline"
					size="xs"
					class="ml-1"
					onclick={() => ws.walk.setFilters([...ws.walk.filters, { kind: "other_codebook", by: "me" }])}
					>Show them</Button
				>
			</p>
		{/if}
	{/if}
	<div class="min-h-0 flex-1 overflow-auto">
		{#if ws.sideBySide}
			<SideBySideHeader {ws} />
		{/if}
		<ul role="tree" aria-label="Codes and groups" class="flex flex-col empty:hidden">
			{#each ws.codebook.tree as node (node.id)}
				{@const state = states.get(node.id)}
				{@const also = node.kind === "code" ? others(node) : []}
				<li
					role="treeitem"
					aria-level={node.depth + 1}
					aria-selected={state === "all"}
					data-testid="node"
					data-node={node.id}
					draggable={!locked}
					data-mine={state ?? "none"}
					data-others={also.length}
					class="flex items-center gap-1 rounded-md py-px {ws.sideBySide ? 'min-w-max' : ''}
					{dropAt?.id === node.id && dropAt.zone === 'before' ? 'border-t-2 border-ring' : ''}
					{dropAt?.id === node.id && dropAt.zone === 'after' ? 'border-b-2 border-ring' : ''}
					{dropAt?.id === node.id && dropAt.zone === 'into' ? 'bg-accent ring-2 ring-ring' : ''}"
					style:padding-left={`${indent(node)}rem`}
					onpointerenter={(e) => describe(node, e.currentTarget)}
					onpointerleave={undescribe}
					onfocusin={(e) => {
					// Only the keyboard: a click focuses too, and must not bring it back.
					if ((e.target as HTMLElement).matches(":focus-visible")) describe(node, e.currentTarget, 0);
				}}
					onfocusout={undescribe}
					ondragstart={(e) => {
					described = null;
					clearTimeout(describing);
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
					<div
						class="flex flex-1 items-center gap-1.5 rounded-md py-px pr-1 pl-1 {ws.sideBySide ? 'w-0' : 'min-w-0'}
						{state === 'all' || also.length > 0 ? 'hover:brightness-95' : 'hover:bg-accent'}"
						style={state === "all" ? solid(node.color) : also.length > 0 || state ? pale(node.color) : undefined}
						style:min-width={ws.sideBySide ? `${Math.max(9 - indent(node), 5)}rem` : undefined}
						data-testid="row"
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
								disabled={!ws.codebook.mine}
								onclick={() => ws.toggleCode(node.id)}
								aria-label={`${node.name}${state === "all" ? " (applied)" : state === "some" ? " (on some)" : ""}${also.length > 0 ? ` (by ${also.join(", ")})` : ""}`}
								aria-describedby={described?.id === node.id ? "code-description" : undefined}
							>
								{node.name}
							</button>
						{:else}
							<span class="min-w-0 flex-1 truncate text-sm font-medium">{node.name}</span>
						{/if}
						{#if also.length > 0 && !ws.sideBySide}
							<span
								class="max-w-24 shrink-0 truncate text-xs"
								aria-hidden="true"
								title={also.join(", ")}
								>{also.join(", ")}</span
							>
						{/if}
						<!-- Side by side, the column says it, and the name needs the room. -->
						{#if state && !(ws.sideBySide && state === "all")}
							<span class="text-xs" aria-hidden="true">{state === "all" ? "✓" : "–"}</span>
						{/if}
						{#if node.duplicate_name}
							<span
								class="rounded-sm bg-background px-0.5 text-xs text-warning"
								title="Another node has this name"
								>duplicate</span
							>
						{/if}
						{#if node.unknown}
							<span
								class="rounded-sm bg-background px-0.5 text-xs text-warning"
								title="Used, but defined in no available coder file"
								>unknown</span
							>
						{/if}
						{#if node.cycle_cancelled}
							<span
								class="rounded-sm bg-background px-0.5 text-xs text-warning"
								title="Two people moved groups into each other; this move was undone. Moving it anywhere clears this."
								>moved back</span
							>
						{/if}
						{#if node.missing_parent}
							<span
								class="rounded-sm bg-background px-0.5 text-xs text-warning"
								title="Its group is defined in no available coder file"
								>no group</span
							>
						{/if}
						<span
							class="text-xs tabular-nums {state || also.length > 0 ? '' : 'text-muted-foreground'}"
							title={countTitle(node)}
							data-testid="count"
							>{node.counts[me] ?? 0}</span
						>
						{#if node.kind === "group" && !locked}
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
						{#if !locked}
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
						{/if}
					</div>
					{#if ws.sideBySide}
						<SideBySideCells {ws} {node} />
					{/if}
				</li>
			{/each}
		</ul>
		{#if ws.codebook.tree.length === 0}
			<p class="text-sm text-muted-foreground">
				{locked ? "This codebook has no codes." : 'No codes yet. Add one with "+ Code".'}
			</p>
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
	</div>
	{#if described && describedNode}
		<Description
			node={describedNode}
			row={described}
			onEnter={() => clearTimeout(describing)}
			onLeave={undescribe}
		/>
	{/if}
</section>

{#if dialog?.kind === "create" || dialog?.kind === "edit"}
	<NodeDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{:else if dialog}
	<ConfirmDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{/if}
