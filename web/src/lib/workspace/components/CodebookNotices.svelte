<script lang="ts">
	// What to know before coding: that the codebook shown is not mine, that mine was deleted, which
	// of my codings were made with another one (SPEC §5.7), that mine of this unit is left out
	// (§3.7), and what changed since I coded it (§4.12).
	import { Button } from "$lib/components/ui/button";
	import { count, moment } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";
	import Recheck from "./Recheck.svelte";
	import WhatChanged from "./WhatChanged.svelte";

	let { ws, onLeave }: { ws: WorkspaceState; onLeave: () => void } = $props();

	const otherCodebook = $derived(ws.walk.filters.some((f) => f.kind === "other_codebook"));
	const mineDeleted = $derived(ws.books.find((b) => b.id === ws.info.my_codebook)?.deleted);
	let listing = $state(false);
</script>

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
	{#if mineDeleted}
		<div
			class="flex flex-col items-start gap-1 rounded-lg border border-warning p-2 text-sm"
			data-testid="own-codebook-deleted"
			role="status"
		>
			<p>
				{ws.nameOf(mineDeleted.by)}
				deleted this codebook, {moment(mineDeleted.t)}. You can go on coding with it, or choose
				another one under Codebooks.
			</p>
			<Button
				variant="outline"
				size="xs"
				onclick={() =>
				ws.run(() =>
					ws.app.execute({ command: "restore_codebook", codebook: ws.info.my_codebook }),
				)}
				>Restore it</Button
			>
		</div>
	{/if}
	{#if ws.currentUnit?.left_out}
		{@const { decided, with_all, coding } = ws.currentUnit.left_out}
		{@const mine = decided.by === ws.app.coderId}
		<div
			class="flex flex-col items-start gap-1 rounded-lg border border-warning p-2 text-sm"
			data-testid="own-left-out"
			role="status"
		>
			<p>
				{mine ? "You" : ws.nameOf(decided.by)}
				left out
				{with_all ? "everything you had done until" : "your codes for this unit,"}
				{moment(decided.t)}.
				{coding.codebook ? `You coded it with "${coding.codebook.name}".` : "You had said:"}
			</p>
			{#if coding.codes}
				<Chips {ws} codes={coding.codes} />
			{/if}
			<Button
				variant="outline"
				size="xs"
				onclick={() =>
				ws.run(() =>
					ws.app.execute({
						command: "bring_back",
						what: with_all
							? { kind: "coder", coder: ws.app.coderId }
							: { kind: "codings", coder: ws.app.coderId, units: [coding.unit] },
					}),
				)}
				>{with_all ? "Count all of it again" : "Count it again"}</Button
			>
		</div>
	{/if}
	{#if ws.outdated?.codebook}
		{@const book = ws.outdated.codebook}
		<div class="rounded-lg border border-warning p-2 text-sm" data-testid="outdated" role="status">
			{#if ws.outdated.codes.length === 0}
				<p class="mb-1">You said with "{book.name}" that nothing applies to this unit.</p>
			{:else}
				<p>You coded this unit with "{book.name}". In "{ws.codebook.codebook.name}":</p>
			{/if}
			<ul class="my-1 pl-4 empty:hidden">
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
	<Recheck {ws} />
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
	{#if ws.info.to_recheck > 0}
		<p class="text-xs" role="status" data-testid="recheck-count">
			{count(ws.info.to_recheck, "unit")}
			to re-check.
			<Button variant="outline" size="xs" class="ml-1" onclick={() => (listing = true)}
				>What changed…</Button
			>
		</p>
	{/if}
	{#if listing}
		<WhatChanged {ws} onClose={() => (listing = false)} />
	{/if}
{/if}
