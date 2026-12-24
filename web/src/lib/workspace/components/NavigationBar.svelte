<script lang="ts">
	// The bar below the units (SPEC §4.8–§4.9): going on by any of the columns that organize
	// them, the search, the filters and the layout. Only this coder's screen changes.
	import ArrowLeftRight from "@lucide/svelte/icons/arrow-left-right";
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import type { Layout } from "$lib/core/types/Layout";
	import type { WorkspaceState } from "../state.svelte";
	import FilterMenu from "./FilterMenu.svelte";
	import SetupEditor from "./SetupEditor.svelte";
	import Stepper from "./Stepper.svelte";

	let {
		ws,
		walking,
		searchBox = $bindable(),
	}: {
		ws: WorkspaceState;
		/** Whether the units are on the screen; if not, only what narrows them is of use. */
		walking: boolean;
		searchBox: HTMLInputElement | null;
	} = $props();

	const page = $derived(ws.walk.result.page);
	const place = $derived(ws.walk.place);

	/** What leaves units out, in words, as the page says it; the search speaks for itself. */
	const chips = $derived.by(() => {
		const groups = Object.keys(ws.walk.within);
		const removers = [
			...ws.walk.filters.map(
				(_, i) => () => ws.walk.setFilters(ws.walk.filters.filter((_, at) => at !== i)),
			),
			...groups.map((field) => () => ws.walk.stayWithin(field, false)),
		];
		return (page?.filters ?? [])
			.slice(0, removers.length)
			.map((words, i) => ({ words, remove: removers[i] }));
	});

	// What is typed, a moment ahead of what is searched.
	let text = $state("");
	let timer: ReturnType<typeof setTimeout> | undefined;
	$effect(() => {
		text = ws.walk.search;
	});
	function search(typed: string) {
		text = typed;
		clearTimeout(timer);
		timer = setTimeout(() => ws.walk.setSearch(typed), 200);
	}

	let describing = $state(false);
</script>

<section
	class="flex flex-col gap-2 border-t bg-muted/40 px-3 py-2 text-sm"
	aria-label="Find your way"
	data-testid="navigation"
>
	{#if chips.length > 0 || ws.walk.search}
		<div class="flex flex-wrap items-center gap-2" data-testid="shown-units">
			<span class="text-muted-foreground" role="status" data-testid="match-count"
				>{page?.total ?? 0}
				of {ws.info.units} units</span
			>
			{#each chips as chip, i (i)}
				<span
					class="flex max-w-72 items-center gap-1 rounded-full bg-secondary py-0.5 pr-1 pl-2.5 text-xs"
					data-testid="filter-chip"
				>
					<span class="truncate" title={chip.words}>{chip.words}</span>
					<Button
						variant="ghost"
						size="icon-xs"
						class="size-5 rounded-full"
						aria-label={`Remove filter: ${chip.words}`}
						onclick={chip.remove}
						>×</Button
					>
				</span>
			{/each}
			<Button variant="ghost" size="xs" onclick={() => ws.walk.showAll()}>Show all</Button>
		</div>
	{/if}

	<div class="flex flex-wrap items-center gap-2">
		{#if walking && page && place}
			{#each place.levels as level, i (i)}
				{#if i > 0 && i < ws.walk.groupFields.length}
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label={`Go by ${level.field} before ${ws.walk.groupFields[i - 1]}`}
						title={`Go by ${level.field} before ${ws.walk.groupFields[i - 1]}`}
						onclick={() => ws.walk.raiseGroup(i)}
					>
						<ArrowLeftRight />
					</Button>
				{/if}
				<Stepper {ws} {level} {i} />
			{/each}
			{#if ws.walk.groupFields.length === 0}
				<Button variant="ghost" size="sm" onclick={() => (describing = true)}
					>Group by a column…</Button
				>
			{/if}
			{#if ws.walk.layout !== "focus" && page.pages > 1}
				<div class="flex items-center gap-1" data-testid="pager">
					<Button
						variant="outline"
						size="icon-sm"
						aria-label="Previous page"
						onclick={() => ws.walk.turn(-1)}
						disabled={page.page === 0}
					>
						<ChevronLeft />
					</Button>
					<span>Page {page.page + 1} of {page.pages}</span>
					<Button
						variant="outline"
						size="icon-sm"
						aria-label="Next page"
						onclick={() => ws.walk.turn(1)}
						disabled={page.page >= page.pages - 1}
					>
						<ChevronRight />
					</Button>
				</div>
			{/if}
			<div class="flex flex-col px-1 text-xs text-muted-foreground">
				<span data-testid="position">{(ws.walk.shownUnit?.position ?? 0) + 1} of {page.total}</span>
				<span data-testid="coded">{place.coded} coded</span>
			</div>
			<Button
				variant="outline"
				size="sm"
				title="The next unit you have not coded (u)"
				disabled={place.next_uncoded === null}
				onclick={() => ws.walk.goToUncoded()}
				>Next uncoded</Button
			>
		{/if}

		<div class="ml-auto flex grow flex-wrap items-center justify-end gap-2">
			<Input
				bind:ref={searchBox}
				type="search"
				class="h-8 w-32 max-w-64 grow bg-background"
				placeholder="Search (/)"
				aria-label="Search"
				value={text}
				oninput={(e) => search(e.currentTarget.value)}
			/>
			<FilterMenu {ws} />
			{#if walking}
				<select
					class="native-select bg-background"
					aria-label="Layout"
					value={ws.walk.layout}
					onchange={(e) => (ws.walk.layout = e.currentTarget.value as Layout)}
				>
					<option value="focus">One at a time</option>
					<option value="list">List</option>
					<option value="table">Table</option>
				</select>
			{/if}
		</div>
	</div>
</section>

{#if describing}
	<SetupEditor {ws} onClose={() => (describing = false)} />
{/if}
