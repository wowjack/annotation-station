<script lang="ts">
	// The codebook (SPEC §5): a tree of groups and codes, with what can be done with it. Side by
	// side, every coder has a column.
	import { tick, untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import { messageOf } from "$lib/errors";
	import { count } from "$lib/text";
	import { commentBox } from "../comments";
	import { Described } from "../described.svelte";
	import type { NodeForm, NodeQuestion } from "../dialogs";
	import { Moving } from "../moving.svelte";
	import type { WorkspaceState } from "../state.svelte";
	import CodebookNotices from "./CodebookNotices.svelte";
	import CodebookRow from "./CodebookRow.svelte";
	import CodeComments from "./CodeComments.svelte";
	import ConfirmDialog from "./ConfirmDialog.svelte";
	import Description from "./Description.svelte";
	import NodeDialog from "./NodeDialog.svelte";
	import NothingApplies from "./NothingApplies.svelte";
	import SideBySideHeader from "./SideBySideHeader.svelte";
	import Trash from "./Trash.svelte";

	let { ws, onLeave }: { ws: WorkspaceState; onLeave: () => void } = $props();

	let dialog = $state<NodeForm | NodeQuestion | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	/** What the last import did, until the next one. */
	let imported = $state("");
	let panel = $state<HTMLElement | null>(null);

	const moving = new Moving(untrack(() => ws));
	const described = new Described(() => panel);
	$effect(() => () => described.stay());

	const states = $derived(ws.codeStates());
	/** A locked codebook can be coded with, not changed (SPEC §5.7). */
	const locked = $derived(ws.codebook.locked);
	const describedNode = $derived(
		described.at && !dialog ? ws.nodes.get(described.at.id) : undefined,
	);

	/** Opens the comments on a code or group, to add one. */
	async function discuss(node: string) {
		ws.commentNode = node;
		await tick();
		document.getElementById(commentBox({ kind: "node", node }))?.focus();
	}

	/** Closes them. The keyboard goes on from where they are opened. */
	async function closeComments() {
		const row = `[data-node="${CSS.escape(ws.commentNode ?? "")}"]`;
		ws.commentNode = null;
		await tick();
		const opens = (button: string) => panel?.querySelector<HTMLElement>(`${row} [${button}]`);
		(opens("data-comments") ?? opens("data-actions"))?.focus();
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
</script>

<svelte:window
	onkeydown={(e) => {
		if (e.key === "Escape") described.hide();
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
		{#if ws.canBeSideBySide}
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
	<CodebookNotices {ws} {onLeave} />
	<div class="min-h-0 flex-1 overflow-auto">
		{#if ws.sideBySide}
			<SideBySideHeader {ws} />
		{/if}
		<NothingApplies {ws} />
		<ul role="tree" aria-label="Codes and groups" class="flex flex-col empty:hidden">
			{#each ws.codebook.tree as node (node.id)}
				<CodebookRow
					{ws}
					{node}
					{moving}
					{described}
					state={states.get(node.id)}
					onDialog={(chosen) => (dialog = chosen)}
					onDiscuss={() => discuss(node.id)}
				/>
			{/each}
		</ul>
		{#if ws.codebook.tree.length === 0}
			<p class="text-sm text-muted-foreground">
				{locked ? "This codebook has no codes." : 'No codes yet. Add one with "+ Code".'}
			</p>
		{/if}

		<Trash {ws} onDiscuss={discuss} />
	</div>
	<CodeComments {ws} onClose={closeComments} />
	{#if described.at && describedNode}
		<Description
			node={describedNode}
			row={described.at}
			onEnter={() => described.stay()}
			onLeave={() => described.hideSoon()}
		/>
	{/if}
</section>

{#if dialog?.kind === "create" || dialog?.kind === "edit"}
	<NodeDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{:else if dialog}
	<ConfirmDialog {ws} mode={dialog} onClose={() => (dialog = null)} />
{/if}
