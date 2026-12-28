<script lang="ts">
	// The unit area (SPEC §4.1): focus, list or table, with group headings.
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Dialog from "$lib/components/ui/dialog";
	import * as Table from "$lib/components/ui/table";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import { count } from "$lib/text";
	import { commentBox } from "../comments";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";
	import Coding from "./Coding.svelte";
	import Comments from "./Comments.svelte";
	import Field from "./Field.svelte";
	import Fields from "./Fields.svelte";
	import Flag from "./Flag.svelte";
	import LeaveOut from "./LeaveOut.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const page = $derived(ws.walk.result.page);
	const layout = $derived(ws.walk.layout);
	const nothing = $derived.by(() => {
		if (ws.info.units === 0)
			return "Every unit of this project is left out. Project info brings them back.";
		const reasons = [ws.walk.filters.length > 0 && "the filters", ws.walk.search && "the search"];
		return `No unit matches ${reasons.filter(Boolean).join(" and ") || "what is picked"}.`;
	});
	const me = $derived(ws.app.coderId);
	const commentUnit = $derived(page?.units.find((u) => u.id === ws.commentUnit) ?? null);

	/** Comments shown on a unit: the others are listed only to keep their replies' place. */
	const commentCount = (unit: PageUnit) =>
		unit.comments.filter((c) => !c.deleted && !c.left_out).length;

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
						<div class="flex items-center justify-between gap-2" data-testid="unit-steps">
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
						<div class="border-t pt-4">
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
			<Button variant="ghost" size="sm" onclick={() => ws.selectAll()}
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
								<Coding {ws} {unit} />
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
								<Table.Head>{shown.field}</Table.Head>
							{/each}
							<Table.Head>My codes</Table.Head>
							<Table.Head>Others</Table.Head>
							<Table.Head>Consensus</Table.Head>
							<Table.Head>Comments</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each page.units as unit, i (unit.id)}
							{#if ws.walk.startsGroup(page.units, i)}
								<Table.Row>
									<Table.Cell
										colspan={ws.tableFields.length + 5}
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
								class={ws.walk.activeUnit === unit.id ? "bg-accent" : ""}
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
									{#each Object.entries(unit.codes).filter(([c]) => c !== me) as [ coder, codes ] (coder)}
										<div class="text-xs" title={ws.nameOf(coder)}>
											{ws.nameOf(coder)}: <Chips {ws} {codes} />
										</div>
									{/each}
								</Table.Cell>
								<Table.Cell class="align-top" data-testid="consensus">
									{#if unit.consensus}
										<span title={ws.setBy(unit.consensus)}
											><Chips {ws} codes={unit.consensus.codes} /></span
										>
									{/if}
								</Table.Cell>
								<Table.Cell class="max-w-48 align-top text-xs">
									{#if commentCount(unit) > 0}
										<button
											type="button"
											class="underline-offset-2 hover:underline"
											onclick={() => (ws.commentUnit = unit.id)}
										>
											{count(commentCount(unit), "comment")}
										</button>
									{/if}
									{#if unit.discuss.length > 0}
										<span class="block text-warning">flagged ({unit.discuss.length})</span>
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

<Dialog.Root
	open={commentUnit !== null}
	onOpenChange={(open) => {
		if (!open) ws.commentUnit = null;
	}}
>
	<Dialog.Content
		onOpenAutoFocus={(e) => {
			// `n` opens this to write a comment: start there, not on the first button.
			e.preventDefault();
			if (ws.commentUnit !== null)
				document.getElementById(commentBox({ kind: "unit", unit: ws.commentUnit }))?.focus();
		}}
	>
		<Dialog.Header><Dialog.Title>Comments and flag</Dialog.Title></Dialog.Header>
		{#if commentUnit}
			<Coding {ws} unit={commentUnit} />
		{/if}
	</Dialog.Content>
</Dialog.Root>
