<script lang="ts">
	// One thing that is new, in full (SPEC §3.9): each change and what to do with it, a note, and
	// what one needs to know to decide.
	import { Label } from "$lib/components/ui/label";
	import { Textarea } from "$lib/components/ui/textarea";
	import type { MergeDetail } from "$lib/core/types";
	import Rich from "$lib/renderers/Rich.svelte";
	import { count } from "$lib/text";
	import CommentHead from "$lib/workspace/components/CommentHead.svelte";
	import Fields from "$lib/workspace/components/Fields.svelte";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";
	import NodeChip from "./NodeChip.svelte";
	import type { Review } from "./review.svelte";
	import Settle from "./Settle.svelte";
	import SettleNew from "./SettleNew.svelte";
	import Value from "./Value.svelte";
	import { kind, listed, title } from "./words";

	let { ws, review, detail }: { ws: WorkspaceState; review: Review; detail: MergeDetail } =
		$props();

	/** The note as it is in its field, if somebody wrote in it, and why it cannot be kept so. */
	let written = $state<string | null>(null);
	let refused = $state<string | null>(null);

	const item = $derived(detail.item);
	const about = $derived(item.about);
	const nameOf = (coder: string) =>
		coder === review.coders.me ? "you" : review.coders.name(coder);
	const uses = $derived(detail.uses.map((u) => `${count(u.units, "unit")} by ${nameOf(u.coder)}`));
	const added = $derived.by(() => {
		const theirs = item.changes.find((c) => c.theirs?.value === "import")?.theirs;
		return theirs?.value === "import" ? theirs.units : 0;
	});
	const others = $derived.by(() => {
		const makers = item.changes.flatMap(({ by }) =>
			by === null || by.by === review.coders.me ? [] : [review.coders.name(by.by)],
		);
		return [...new Set(makers)];
	});
	const restored = $derived(
		item.changes.some(
			({ change, theirs }) =>
				change.about === "node" &&
				change.part === "deleted" &&
				theirs?.value === "on" &&
				!theirs.on,
		),
	);
</script>

<article class="flex flex-col gap-4 p-3" data-testid="merge-detail">
	<header class="flex flex-col gap-1">
		<span class="text-xs text-muted-foreground">{kind(about)}</span>
		<h3 class="flex flex-wrap items-center gap-2 font-semibold break-words">
			{#if item.node}
				<NodeChip node={item.node} />
			{:else}
				{title(item)}
			{/if}
		</h3>
		{#if item.node && item.place.length > 0}
			<p class="text-sm text-muted-foreground">In {item.place.join(" › ")}</p>
		{/if}
	</header>

	{#if detail.reply_to}
		<blockquote class="border-l-2 pl-2 text-sm text-muted-foreground">
			In reply to {nameOf(detail.reply_to.by)}:
			<span class="break-words whitespace-pre-wrap">{detail.reply_to.text}</span>
		</blockquote>
	{/if}

	{#each item.changes as view (JSON.stringify(view.change))}
		{#if view.change.about === "new_node"}
			<SettleNew {review} {view} candidates={detail.candidates} />
		{:else}
			<Settle {review} {view} />
		{/if}
	{/each}

	{#if detail.on}
		{@const on = detail.on}
		<div class="flex flex-col gap-1.5">
			<Label for="merge-note"
				>{others.length > 0 ? `A note for ${listed(others)}` : "A note"}</Label
			>
			<Textarea
				id="merge-note"
				maxlength={10000}
				placeholder="Becomes a comment of yours here when you merge."
				value={written ?? detail.note}
				aria-invalid={refused !== null}
				oninput={(e) => {
					written = e.currentTarget.value;
					refused = review.note(on, written);
				}}
			/>
			{#if refused}
				<p class="text-sm text-destructive" role="alert">This note is not kept: {refused}.</p>
			{/if}
		</div>
	{/if}

	{#if detail.fields && item.unit}
		<section class="rounded-lg border p-3" aria-label="The unit">
			<Fields
				{ws}
				alone
				unit={{ id: item.unit.id, fields: detail.fields, prev: null, next: null }}
			/>
		</section>
	{/if}
	{#if detail.codings.length > 0 || detail.consensus}
		<section class="flex flex-col gap-1.5 text-sm" aria-labelledby="merge-codings">
			<h4 id="merge-codings" class="font-medium">Codes on it, as they come out</h4>
			<dl
				class="grid grid-cols-[auto_1fr] items-baseline gap-x-3 gap-y-1"
				data-testid="merge-codings"
			>
				{#each detail.codings as { coder, codes, flag } (coder)}
					<dt class="text-muted-foreground">
						{review.coders.name(coder)}{coder === review.coders.me ? " (you)" : ""}
					</dt>
					<dd><Value {about} value={{ value: "codes", codes, flag, codebook: null }} /></dd>
				{/each}
				{#if detail.consensus}
					<dt class="text-muted-foreground">Consensus</dt>
					<dd>
						<Value
							{about}
							value={{ value: "codes", codes: detail.consensus, flag: false, codebook: null }}
						/>
					</dd>
				{/if}
			</dl>
		</section>
	{/if}
	{#if detail.withheld}
		<p class="text-sm text-muted-foreground" data-testid="merge-withheld">
			Units are coded independently, and you have not coded this one. What others said about it is
			withheld until you have.
		</p>
	{/if}
	{#if uses.length > 0}
		<p class="text-sm text-muted-foreground" data-testid="merge-uses">On {listed(uses)}.</p>
	{/if}
	{#if detail.comments.length > 0}
		<section class="flex flex-col gap-1.5 text-sm" aria-labelledby="merge-comments">
			<h4 id="merge-comments" class="font-medium">Comments on it, as they come out</h4>
			<ul class="flex flex-col gap-2" data-testid="merge-comments">
				{#each detail.comments as comment (comment.id)}
					<li class={comment.reply_to !== null ? "ml-3 border-l-2 pl-3" : ""}>
						<CommentHead {comment} author={review.coders.name(comment.coder)} />
						<p class="break-words whitespace-pre-wrap empty:hidden">
							<Rich text={comment.text} codes={ws.codeLookup} search={null} />
						</p>
					</li>
				{/each}
			</ul>
		</section>
	{/if}
	{#if detail.nodes.length > 0}
		<section class="flex flex-col gap-1.5 text-sm" aria-labelledby="merge-nodes">
			<h4 id="merge-nodes" class="font-medium">
				{about.about === "new_codebook"
					? "What is in it"
					: restored
						? "Restored with it"
						: "Deleted with it"}
			</h4>
			<ul class="flex flex-col gap-1">
				{#each detail.nodes as { node, depth } (node.id)}
					<li class="flex" style:padding-left={`${depth}rem`}><NodeChip {node} /></li>
				{/each}
			</ul>
		</section>
	{/if}
	{#if detail.units.length > 0}
		<section class="flex flex-col gap-1.5 text-sm" aria-labelledby="merge-units">
			<h4 id="merge-units" class="font-medium">
				{added > detail.units.length ? `The first ${detail.units.length} of them` : "The units"}
			</h4>
			<ul class="flex flex-col divide-y rounded-lg border">
				{#each detail.units as unit (unit.id)}
					<li class="px-2.5 py-1.5">
						{#if unit.groups.length > 0}
							<span class="block text-xs text-muted-foreground">{unit.groups.join(" › ")}</span>
						{/if}
						<span class="line-clamp-2 break-words">{unit.text || `Unit ${unit.id}`}</span>
					</li>
				{/each}
			</ul>
		</section>
	{/if}
</article>
