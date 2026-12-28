<script lang="ts">
	// The project as it was before the last merges, and before units were added (SPEC §3.10).
	import { Button } from "$lib/components/ui/button";
	import type { Earlier } from "$lib/session/earlier";
	import { moment } from "$lib/text";

	let { states, onChosen }: { states: Earlier[]; onChosen: (at: number) => void } = $props();

	function before({ followed }: Earlier): string {
		if (followed === null) return "";
		const by = followed.by || "somebody";
		switch (followed.what) {
			case "merge":
				return `Before ${by} merged ${followed.file}`;
			case "add":
				return `Before ${by} added units from ${followed.file}`;
			case "return":
				return `Before ${by} went back to ${moment(followed.to)}`;
		}
	}
</script>

{#if states.length > 0}
	<section class="flex flex-col gap-2" aria-labelledby="earlier-title">
		<h3 id="earlier-title" class="font-semibold">Earlier states</h3>
		<p class="text-sm text-muted-foreground">
			The project as it was before the last merges, and before units were added. This is kept in
			this browser only.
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
						onclick={() => onChosen(state.at)}
						>Go back…</Button
					>
				</li>
			{/each}
		</ul>
	</section>
{/if}
