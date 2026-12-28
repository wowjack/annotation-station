<script lang="ts">
	// Everything that is left out, by whom and when, and the way back (SPEC §3.7).
	import { tick } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import type { LeftOutCoding } from "$lib/core/types/LeftOutCoding";
	import type { LeftOutWork } from "$lib/core/types/LeftOutWork";
	import type { Work } from "$lib/core/types/Work";
	import { focusLost } from "$lib/keys";
	import { count, moment } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	/** Up to this many are listed right away, and at most this many at all. */
	const FEW = 3;
	const LISTED = 100;

	const entries = $derived(ws.app.query({ query: "left_out" }).entries);

	function heading(what: LeftOutWork, t: number): string {
		switch (what.kind) {
			case "coder": {
				const parts = [count(what.units, "unit"), count(what.comments, "comment")];
				return `Everything ${ws.nameOf(what.coder)} had done by ${moment(t)}: ${parts.join(", ")}`;
			}
			case "codings":
				return `${ws.nameOf(what.coder)}'s work on ${count(what.units.length, "unit")}`;
			case "comments":
				return `${count(what.comments.length, "comment")} by ${ws.nameOf(what.coder)}`;
			case "units":
				return count(what.units.length, "unit");
			case "batch":
				return `${count(what.units, "unit")} from ${ws.sourceOf(what.batch)}`;
		}
	}

	/** How many there are in an entry that can come back one by one. */
	const listed = (what: LeftOutWork): number =>
		what.kind === "codings" || what.kind === "units"
			? what.units.length
			: what.kind === "comments"
				? what.comments.length
				: 0;

	/** Everything an entry is about, as the command that brings it back names it. */
	function whole(what: LeftOutWork): Work {
		switch (what.kind) {
			case "coder":
				return { kind: "coder", coder: what.coder };
			case "codings":
				return { ...what, units: what.units.map((u) => u.unit) };
			case "comments":
				return { ...what, comments: what.comments.map((c) => c.id) };
			case "units":
				return { kind: "units", units: what.units.map((u) => u.id) };
			case "batch":
				return { kind: "batch", batch: what.batch };
		}
	}

	/** A unit in a few words: the first field shown in tables. */
	const excerpt = (fields: Record<string, string>) => fields[ws.tableFields[0]?.field ?? ""] ?? "";

	let box = $state<HTMLElement | null>(null);

	/** The button goes with what comes back: the keyboard goes on from the list. */
	async function back(what: Work) {
		ws.run(() => ws.app.execute({ command: "bring_back", what }));
		await tick();
		if (focusLost()) box?.focus();
	}
</script>

{#snippet one(name: string, what: Work)}
	<Button
		variant="outline"
		size="xs"
		class="ml-auto"
		aria-label={`Bring back ${name}`}
		onclick={() => back(what)}
		>Bring back</Button
	>
{/snippet}

{#snippet withheld()}
	<span class="text-muted-foreground italic">withheld until you have coded the unit</span>
{/snippet}

{#snippet coding(out: LeftOutCoding)}
	<span class="shrink-0 font-medium">{out.unit}</span>
	{#if out.withheld}
		{@render withheld()}
	{:else if out.codebook}
		<span>coded with "{out.codebook.name}"</span>
	{:else if out.codes}
		<Chips {ws} codes={out.codes} />
	{/if}
	{#if out.flagged}
		<span class="text-muted-foreground">flagged</span>
	{/if}
{/snippet}

{#snippet items(what: LeftOutWork, n: number)}
	{#if what.kind === "codings"}
		{#each what.units.slice(0, LISTED) as out (out.unit)}
			<li class="flex items-center gap-2" data-testid="left-out-item">
				{@render coding(out)}
				{@render one(`unit ${out.unit}`, { ...what, units: [out.unit] })}
			</li>
		{/each}
	{:else if what.kind === "comments"}
		{#each what.comments.slice(0, LISTED) as comment (comment.id)}
			<li class="flex items-center gap-2" data-testid="left-out-item">
				<span class="shrink-0 font-medium"
					>{comment.on.kind === "unit" ? comment.on.unit : (comment.node?.name ?? "A code of another codebook")}</span
				>
				{#if comment.text === null}
					{@render withheld()}
				{:else}
					<span class="truncate" title={comment.text}>{comment.text}</span>
				{/if}
				{@render one(comment.text === null ? "a comment" : `"${comment.text}"`, {
	...what,
	comments: [comment.id],
})}
			</li>
		{/each}
	{:else if what.kind === "units"}
		{#each what.units.slice(0, LISTED) as unit (unit.id)}
			<li class="flex items-center gap-2" data-testid="left-out-item">
				<span class="shrink-0 font-medium">{unit.id}</span>
				<span class="truncate text-muted-foreground">{excerpt(unit.fields)}</span>
				{@render one(`unit ${unit.id}`, { kind: "units", units: [unit.id] })}
			</li>
		{/each}
	{/if}
	{#if n > LISTED}
		<li class="text-muted-foreground">and {n - LISTED} more</li>
	{/if}
{/snippet}

<div bind:this={box} tabindex="-1" class="outline-none">
	{#if entries.length === 0}
		<p class="text-sm text-muted-foreground" data-testid="nothing-left-out">Nothing is left out.</p>
	{:else}
		<ul class="flex flex-col divide-y" aria-label="Left out">
			{#each entries as { decided, what }, i (`${decided.t} ${what.kind} ${i}`)}
				{@const title = heading(what, decided.t)}
				{@const n = listed(what)}
				<li class="flex flex-col gap-1 py-2 text-sm" data-testid="left-out" data-kind={what.kind}>
					<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
						<span>{title}</span>
						<span class="text-muted-foreground"
							>left out by {ws.nameOf(decided.by)}, {moment(decided.t)}</span
						>
						{@render one(title, whole(what))}
					</div>
					{#if n > 0}
						<details open={n <= FEW}>
							<summary class="w-fit cursor-pointer text-muted-foreground">Show</summary>
							<ul class="mt-1 flex flex-col gap-1 pl-4">
								{@render items(what, n)}
							</ul>
						</details>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>
