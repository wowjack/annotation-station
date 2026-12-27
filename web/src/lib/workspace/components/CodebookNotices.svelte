<script lang="ts">
	// What to know when several codebooks are in play (SPEC §5.7): that the one shown is not
	// mine, and which of my codings were made with another one.
	import { Button } from "$lib/components/ui/button";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, onLeave }: { ws: WorkspaceState; onLeave: () => void } = $props();

	const otherCodebook = $derived(ws.walk.filters.some((f) => f.kind === "other_codebook"));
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
