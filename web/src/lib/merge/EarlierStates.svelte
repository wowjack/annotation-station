<script lang="ts">
	// The project as it was before the last merges, and going back to that (SPEC §3.10).
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import type { Earlier } from "$lib/session/earlier";
	import { moment } from "$lib/text";

	let {
		states,
		asking = $bindable(),
		onReturn,
	}: {
		states: Earlier[];
		/** The state that is about to be gone back to. */
		asking: Earlier | null;
		onReturn: (at: number) => void;
	} = $props();

	function goBack() {
		const state = asking;
		asking = null;
		if (state) onReturn(state.at);
	}

	function before({ followed }: Earlier): string {
		if (followed === null) return "";
		const by = followed.by || "somebody";
		return followed.what === "merge"
			? `Before ${by} merged ${followed.file}`
			: `Before ${by} went back to ${moment(followed.to)}`;
	}
</script>

{#if states.length > 0}
	<section class="flex flex-col gap-2" aria-labelledby="earlier-title">
		<h3 id="earlier-title" class="font-semibold">Earlier states</h3>
		<p class="text-sm text-muted-foreground">
			The project as it was before the last merges. This is kept in this browser only.
		</p>
		<ul class="flex flex-col divide-y rounded-lg border text-sm">
			{#each states as state (state.at)}
				<li class="flex flex-wrap items-center gap-x-3 gap-y-1 px-3 py-2" data-testid="earlier">
					<span>{moment(state.at)}</span>
					<span class="min-w-0 flex-1 break-words text-muted-foreground">{before(state)}</span>
					<Button
						variant="outline"
						size="xs"
						aria-label={`Go back to ${moment(state.at)}`}
						onclick={() => (asking = state)}
						>Go back…</Button
					>
				</li>
			{/each}
		</ul>
	</section>
{/if}

<Dialog.Root
	open={asking !== null}
	onOpenChange={(open) => {
		if (!open) asking = null;
	}}
>
	<Dialog.Content>
		{#if asking}
			<Dialog.Header>
				<Dialog.Title>Go back to {moment(asking.at)}?</Dialog.Title>
				<Dialog.Description>
					Everything that was done in this project since then is gone from it, also what you coded.
					The project as it is now is kept among the earlier states, so you can undo this too.
				</Dialog.Description>
			</Dialog.Header>
			<div class="flex gap-2">
				<Button onclick={goBack}>Go back</Button>
				<Button variant="ghost" onclick={() => (asking = null)}>Cancel</Button>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
