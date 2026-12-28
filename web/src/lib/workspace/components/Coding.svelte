<script lang="ts">
	// What everyone did with one unit besides its codes, which the codebook shows (SPEC §4.2):
	// flags and comments, as a list card and the tables' dialog show them.
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";
	import Comments from "./Comments.svelte";
	import Flag from "./Flag.svelte";
	import Withheld from "./Withheld.svelte";

	let {
		ws,
		unit,
		onCompare,
	}: { ws: WorkspaceState; unit: PageUnit; onCompare?: (unit: string) => void } = $props();
</script>

<div class="flex flex-col gap-3" data-testid="coding">
	<div class="flex"><Flag {ws} {unit} /></div>
	{#if onCompare}
		<Withheld {unit} {onCompare} />
	{/if}
	<Comments {ws} on={{ kind: "unit", unit: unit.id }} comments={unit.comments} />
</div>
