<script lang="ts">
	// The unit area (SPEC §4.1): focus, list or table, with group headings.
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import { toRead } from "../comments";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";
	import Coding from "./Coding.svelte";
	import Comments from "./Comments.svelte";
	import CommentsDialog from "./CommentsDialog.svelte";
	import Field from "./Field.svelte";
	import FieldName from "./FieldName.svelte";
	import Fields from "./Fields.svelte";
	import Flag from "./Flag.svelte";
	import LeaveOut from "./LeaveOut.svelte";
	import Withheld from "./Withheld.svelte";

	let {
		ws,
		onCompare,
	}: {
		ws: WorkspaceState;
		/** Shows everybody's work on a unit. */
		onCompare: (unit: string) => void;
	} = $props();

	const page = $derived(ws.walk.result.page);
	const layout = $derived(ws.walk.layout);
	const nothing = $derived.by(() => {
		if (ws.info.units === 0)
			return "Every unit of this project is left out. Project info brings them back.";
		const reasons = [ws.walk.filters.length > 0 && "the filters", ws.walk.search && "the search"];
		return `No unit matches ${reasons.filter(Boolean).join(" and ") || "what is picked"}.`;
	});
	const me = $derived(ws.app.coderId);
	/** While units are coded independently, no consensus is shown here (SPEC §4.11). */
	const columns = $derived([
		"My codes",
		"Others",
		...(ws.info.independent ? [] : ["Consensus"]),
		"Comments",
	]);
	const commentUnit = $derived(page?.units.find((u) => u.id === ws.commentUnit) ?? null);
	$effect(() => {
		// Its comments are closed once it leaves the page, and do not open by themselves later.
		if (commentUnit === null) ws.commentUnit = null;
	});

	/** Changes when other units are put on the screen, not when they are coded. */
	const screenful = $derived(`${layout} ${page?.page} ${page?.total}`);

	$effect(() => {
		// Keep the active unit in view while moving with the keyboard or the bar below.
		void screenful;
		if (ws.walk.activeUnit && layout !== "focus")
			document.getElementById(`unit-${ws.walk.activeUnit}`)?.scrollIntoView({ block: "nearest" });
	});

	function check(e: MouseEvent, unit: string) {
		ws.toggleSelected(unit, e.shiftKey);
	}
</script>

{#snippet leaveOut(units: string[])}
	{@const one = units.length === 1}
	<LeaveOut
		{ws}
		size="sm"
		next="select-all"
		what={{ kind: "units", units }}
		title={one ? `Leave out unit ${units[0]}?` : `Leave out ${units.length} units?`}
		text={one
			? "It will not be shown, counted or exported, nor will anyone's codes, flags and comments on it."
			: "They will not be shown, counted or exported, nor will anyone's codes, flags and comments on them."}
	/>
{/snippet}

{#if ws.walk.result.error}
	<p class="text-destructive" role="alert">These units cannot be shown: {ws.walk.result.error}</p>
{:else if page}
	{#if page.total === 0}
		<p class="text-muted-foreground" data-testid="no-units">
			{nothing}
		</p>
	{:else if layout === "focus"}
		{@const unit = page.units[0]}
		{#if unit}
			<div
				class="flex flex-col gap-3"
				id={`unit-${unit.id}`}
				data-testid="unit"
				data-unit={unit.id}
			>
				<Card.Root>
					<Card.Content class="flex flex-col gap-4 pt-4">
						<div class="flex flex-wrap items-center justify-between gap-2" data-testid="unit-steps">
							<Button
								variant="outline"
								size="sm"
								onclick={() => ws.walk.turn(-1)}
								disabled={page.page === 0}
							>
								<ChevronLeft />Previous
							</Button>
							<div class="flex items-center gap-2">
								<Flag {ws} {unit} />
								{@render leaveOut([unit.id])}
							</div>
							<Button
								variant="outline"
								size="sm"
								onclick={() => ws.walk.turn(1)}
								disabled={page.page >= page.pages - 1}
							>
								Next<ChevronRight />
							</Button>
						</div>
						<div class="text-base"><Fields {ws} {unit} /></div>
						<div class="flex flex-col gap-3 border-t pt-4">
							<Withheld {unit} {onCompare} />
							{#key unit.id}
								<Comments {ws} on={{ kind: "unit", unit: unit.id }} comments={unit.comments} />
							{/key}
						</div>
					</Card.Content>
				</Card.Root>
			</div>
		{/if}
	{:else}
		<div class="flex flex-wrap items-center gap-3 text-sm" data-testid="selection-bar">
			{#if ws.selection.size > 0}
				<span data-testid="selected">{ws.selection.size} selected</span>
				<Button variant="ghost" size="sm" onclick={() => ws.selection.clear()}
					>Clear selection</Button
				>
				{@render leaveOut([...ws.selection])}
			{/if}
			<Button id="select-all" variant="ghost" size="sm" onclick={() => ws.selectAll()}
				>Select all {page.total} shown</Button
			>
		</div>
		{#if layout === "list"}
			<div class="flex flex-col gap-3">
				{#each page.units as unit, i (unit.id)}
					{#if ws.walk.startsGroup(page.units, i)}
						<h2 class="pt-2 font-semibold" data-testid="group">
							{ws.walk.groupLabel(unit)}
						</h2>
					{/if}
					<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
					<div
						id={`unit-${unit.id}`}
						data-testid="unit"
						data-unit={unit.id}
						class="rounded-xl border p-3 {ws.walk.activeUnit === unit.id ? 'ring-2 ring-ring' : ''}"
						onclick={() => (ws.walk.activeUnit = unit.id)}
					>
						<div class="flex gap-3">
							<input
								type="checkbox"
								class="mt-1"
								aria-label={`Select unit ${unit.id}`}
								checked={ws.selection.has(unit.id)}
								onclick={(e) => check(e, unit.id)}
							>
							<div class="flex flex-1 flex-col gap-3">
								<Fields {ws} {unit} />
								<Coding {ws} {unit} {onCompare} />
							</div>
						</div>
					</div>
				{/each}
			</div>
		{:else}
			<div class="overflow-x-auto rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="w-8"><span class="sr-only">Selected</span></Table.Head>
							{#each ws.tableFields as shown, i (i)}
								<Table.Head><FieldName {ws} {shown} /></Table.Head>
							{/each}
							{#each columns as column (column)}
								<Table.Head>{column}</Table.Head>
							{/each}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each page.units as unit, i (unit.id)}
							{#if ws.walk.startsGroup(page.units, i)}
								<Table.Row>
									<Table.Cell
										colspan={ws.tableFields.length + columns.length + 1}
										class="font-semibold"
										data-testid="group"
									>
										{ws.walk.groupLabel(unit)}
									</Table.Cell>
								</Table.Row>
							{/if}
							<Table.Row
								id={`unit-${unit.id}`}
								data-testid="unit"
								data-unit={unit.id}
								class={ws.walk.activeUnit === unit.id ? "bg-accent hover:bg-accent" : ""}
								onclick={() => (ws.walk.activeUnit = unit.id)}
							>
								<Table.Cell>
									<input
										type="checkbox"
										aria-label={`Select unit ${unit.id}`}
										checked={ws.selection.has(unit.id)}
										onclick={(e) => check(e, unit.id)}
									>
								</Table.Cell>
								{#each ws.tableFields as shown, j (j)}
									<Table.Cell class="max-w-80 align-top"
										><Field
											{unit}
											{shown}
											search={ws.walk.search || null}
											codes={ws.codeLookup}
											full={ws.fullCode}
										/></Table.Cell
									>
								{/each}
								{@const mine = unit.codes[me]}
								<Table.Cell class="align-top" data-testid="my-codes">
									{#if mine}
										<Chips {ws} codes={mine} />
									{/if}
								</Table.Cell>
								<Table.Cell class="align-top" data-testid="other-codes">
									<Withheld {unit} brief {onCompare} />
									{#each Object.entries(unit.codes).filter(([c]) => c !== me) as [ coder, codes ] (coder)}
										<div class="text-xs" title={ws.nameOf(coder)}>
											{ws.nameOf(coder)}: <Chips {ws} {codes} />
										</div>
									{/each}
								</Table.Cell>
								{#if !ws.info.independent}
									<Table.Cell class="align-top" data-testid="consensus">
										{#if unit.consensus}
											<span title={ws.setBy(unit.consensus)}
												><Chips {ws} codes={unit.consensus.codes} /></span
											>
										{/if}
									</Table.Cell>
								{/if}
								<Table.Cell class="max-w-48 align-top text-xs">
									{@const said = toRead(unit.comments)}
									<Button
										variant={said ? "outline" : "ghost"}
										size="xs"
										aria-label={`${said ?? "Comment or flag"} on unit ${unit.id}`}
										onclick={() => (ws.commentUnit = unit.id)}
										>{said ?? "Comment"}</Button
									>
									{#if unit.flagged_by.length > 0}
										<span class="block text-warning">flagged ({unit.flagged_by.length})</span>
									{/if}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{/if}
	{/if}
{/if}

<CommentsDialog {ws} unit={commentUnit} onClose={() => (ws.commentUnit = null)} {onCompare} />
