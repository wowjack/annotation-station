<script lang="ts">
	// Above the units: where one is in the groups (SPEC §4.8), what is filtered out (§4.9)
	// and the layout. Only this coder's screen changes.
	import { Button } from "$lib/components/ui/button";
	import type { Layout } from "$lib/core/types/Layout";
	import type { WorkspaceState } from "../state.svelte";
	import FilterMenu from "./FilterMenu.svelte";
	import GroupPickers from "./GroupPickers.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	/** The filters in words; the page also names the search and the picked groups. */
	const words = $derived((ws.result.page?.filters ?? []).slice(0, ws.filters.length));
</script>

<div class="flex flex-wrap items-center gap-x-5 gap-y-2 border-b px-3 py-2 text-sm">
	<GroupPickers {ws} />
	<div class="flex flex-wrap items-center gap-2">
		<FilterMenu {ws} />
		{#each words as filter, i (i)}
			<span
				class="flex max-w-72 items-center gap-1 rounded-full bg-secondary py-0.5 pr-1 pl-2.5 text-xs"
				data-testid="filter-chip"
			>
				<span class="truncate" title={filter}>{filter}</span>
				<Button
					variant="ghost"
					size="icon-xs"
					class="size-5 rounded-full"
					aria-label={`Remove filter: ${filter}`}
					onclick={() => ws.setFilters(ws.filters.filter((_, at) => at !== i))}
					>×</Button
				>
			</span>
		{/each}
	</div>
	<select
		class="ml-auto h-8 rounded-lg border border-input bg-transparent px-2 text-sm"
		aria-label="Layout"
		value={ws.layout}
		onchange={(e) => (ws.layout = e.currentTarget.value as Layout)}
	>
		<option value="focus">One at a time</option>
		<option value="list">List</option>
		<option value="table">Table</option>
	</select>
</div>
