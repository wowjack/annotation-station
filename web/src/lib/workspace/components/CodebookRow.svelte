<script lang="ts">
	// A code or group in the codebook (SPEC §5.4). Clicking a code applies it to the target.
	// What is on the current unit is filled in: solid if I applied it, pale if only others did.
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import { pale, solid } from "../colors";
	import type { Described } from "../described.svelte";
	import type { NodeForm, NodeQuestion } from "../dialogs";
	import type { Moving } from "../moving.svelte";
	import { CONSENSUS, type WorkspaceState } from "../state.svelte";
	import CommentCount from "./CommentCount.svelte";
	import NodeMenus from "./NodeMenus.svelte";
	import SideBySideCells from "./SideBySideCells.svelte";

	let {
		ws,
		node,
		state,
		moving,
		described,
		onDialog,
		onDiscuss,
	}: {
		ws: WorkspaceState;
		node: TreeNode;
		/** Whether all or some of the units a click applies to carry it in my coding. */
		state: "all" | "some" | undefined;
		moving: Moving;
		described: Described;
		onDialog: (dialog: NodeForm | NodeQuestion) => void;
		onDiscuss: () => void;
	} = $props();

	const me = $derived(ws.app.coderId);
	const locked = $derived(ws.codebook.locked);
	const zone = $derived(moving.zoneAt(node));
	/** How far in the row starts. Side by side, its name is that much narrower: the columns line up. */
	const indent = $derived(0.25 + node.depth);
	/** The others who applied the code to the current unit (the consensus has a column of its own). */
	const also = $derived(
		(node.kind === "code" ? (ws.appliedBy.get(node.id) ?? []) : [])
			.filter((c) => c !== me && c !== CONSENSUS)
			.map((c) => ws.nameOf(c)),
	);
	const counts = $derived(
		Object.entries(node.counts)
			.map(([c, k]) => `${ws.nameOf(c)}: ${k}`)
			.join(", ") || "Not used yet",
	);
	/** What is wrong with it, mostly through what others did at the same time (SPEC §5.3). */
	const problems = $derived(
		[
			{ is: node.duplicate_name, label: "duplicate", why: "Another node has this name" },
			{
				is: node.unknown,
				label: "unknown",
				why: "Used, but defined in no available coder file",
			},
			{
				is: node.cycle_cancelled,
				label: "moved back",
				why: "Two people moved groups into each other; this move was undone. Moving it anywhere clears this.",
			},
			{
				is: node.missing_parent,
				label: "no group",
				why: "Its group is defined in no available coder file",
			},
		].filter((p) => p.is),
	);
</script>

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
	{zone === 'before' ? 'border-t-2 border-ring' : ''}
	{zone === 'after' ? 'border-b-2 border-ring' : ''}
	{zone === 'into' ? 'bg-accent ring-2 ring-ring' : ''}"
	style:padding-left={`${indent}rem`}
	onpointerenter={(e) => described.show(node, e.currentTarget)}
	onpointerleave={() => described.hideSoon()}
	onfocusin={(e) => {
		// Only the keyboard: a click focuses too, and must not bring it back.
		if ((e.target as HTMLElement).matches(":focus-visible"))
			described.show(node, e.currentTarget, 0);
	}}
	onfocusout={() => described.hideSoon()}
	ondragstart={(e) => {
		described.hide();
		moving.start(e, node);
	}}
	ondragover={(e) => moving.over(e, node)}
	ondragleave={() => moving.leave(node)}
	ondrop={(e) => moving.drop(e, node)}
	ondragend={() => moving.end()}
>
	<div
		class="flex flex-1 items-center gap-1.5 rounded-md py-px pr-1 pl-1 {ws.sideBySide ? 'w-0' : 'min-w-0'}
		{state === 'all' || also.length > 0 ? 'hover:brightness-95' : 'hover:bg-accent'}"
		style={state === "all" ? solid(node.color) : also.length > 0 || state ? pale(node.color) : undefined}
		style:min-width={ws.sideBySide ? `${Math.max(9 - indent, 5)}rem` : undefined}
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
				aria-describedby={described.at?.id === node.id ? "code-description" : undefined}
			>
				{node.name}
			</button>
		{:else}
			<span class="min-w-0 flex-1 truncate text-sm font-medium">{node.name}</span>
		{/if}
		{#if also.length > 0 && !ws.sideBySide}
			<span class="max-w-24 shrink-0 truncate text-xs" aria-hidden="true" title={also.join(", ")}
				>{also.join(", ")}</span
			>
		{/if}
		<!-- Side by side, the column says it, and the name needs the room. -->
		{#if state && !(ws.sideBySide && state === "all")}
			<span class="text-xs" aria-hidden="true">{state === "all" ? "✓" : "–"}</span>
		{/if}
		{#each problems as problem (problem.label)}
			<span class="rounded-sm bg-background px-0.5 text-xs text-warning" title={problem.why}
				>{problem.label}</span
			>
		{/each}
		{#if node.comments > 0}
			<CommentCount comments={node.comments} name={node.name} onclick={onDiscuss} />
		{/if}
		<span
			class="text-xs tabular-nums {state || also.length > 0 ? '' : 'text-muted-foreground'}"
			title={counts}
			data-testid="count"
			>{node.counts[me] ?? 0}</span
		>
		<NodeMenus {node} {locked} {moving} {onDialog} {onDiscuss} />
	</div>
	{#if ws.sideBySide}
		<SideBySideCells {ws} who={ws.appliedBy.get(node.id) ?? []} color={node.color} />
	{/if}
</li>
