<script lang="ts">
	// The unit area (SPEC §4.1): focus, list or table, with group headings and paging.
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Dialog from "$lib/components/ui/dialog";
	import * as Table from "$lib/components/ui/table";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";
	import Coding from "./Coding.svelte";
	import Field from "./Field.svelte";
	import Fields from "./Fields.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const page = $derived(ws.result.page);
	const layout = $derived(ws.view.layout);
	const me = $derived(ws.app.coderId);
	const groupLabel = (g: string | null) => (g === null ? "" : g.trim() === "" ? "(empty)" : g);
	/** Whether a group heading goes before the unit at this index of the page. */
	const headingBefore = (units: PageUnit[], i: number) =>
		ws.view.group_by !== null && (i === 0 || units[i - 1]?.group !== units[i]?.group);
	const noteUnit = $derived(page?.units.find((u) => u.id === ws.noteUnit) ?? null);

	$effect(() => {
		// Keep the active unit in view while moving with the keyboard.
		if (ws.activeUnit)
			document.getElementById(`unit-${ws.activeUnit}`)?.scrollIntoView({ block: "nearest" });
	});

	function check(e: MouseEvent, unit: string) {
		ws.toggleSelected(unit, e.shiftKey);
	}
</script>

{#if ws.result.error}
	<p class="text-destructive" role="alert">This view cannot be shown: {ws.result.error}</p>
{:else if page}
	{#if page.total === 0}
		<p class="text-muted-foreground" data-testid="no-units">
			No unit matches this view{ws.search ? " and search" : ""}.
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
				<div class="flex items-center gap-3 text-sm text-muted-foreground">
					<Button variant="outline" size="sm" onclick={() => ws.turn(-1)} disabled={ws.page === 0}
						>Previous</Button
					>
					<span data-testid="position">{unit.position + 1} of {page.total}</span>
					<Button
						variant="outline"
						size="sm"
						onclick={() => ws.turn(1)}
						disabled={ws.page >= page.pages - 1}
						>Next</Button
					>
					{#if unit.group !== null}
						<span data-testid="group">{ws.view.group_by}: {groupLabel(unit.group)}</span>
					{/if}
				</div>
				<Card.Root>
					<Card.Content class="flex flex-col gap-4 pt-4">
						<div class="text-base"><Fields {ws} {unit} /></div>
						<Coding {ws} {unit} />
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
			{/if}
			<Button variant="ghost" size="sm" onclick={() => ws.selectAll()}
				>Select all {page.total} in this view</Button
			>
		</div>
		{#if layout === "list"}
			<div class="flex flex-col gap-3">
				{#each page.units as unit, i (unit.id)}
					{#if headingBefore(page.units, i)}
						<h2 class="pt-2 font-semibold" data-testid="group">
							{ws.view.group_by}: {groupLabel(unit.group)}
						</h2>
					{/if}
					<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
					<div
						id={`unit-${unit.id}`}
						data-testid="unit"
						data-unit={unit.id}
						class="rounded-xl border p-3 {ws.activeUnit === unit.id ? 'ring-2 ring-ring' : ''}"
						onclick={() => (ws.activeUnit = unit.id)}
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
							{#each ws.view.fields as shown, i (i)}
								<Table.Head>{shown.field}</Table.Head>
							{/each}
							<Table.Head>My codes</Table.Head>
							<Table.Head>Others</Table.Head>
							<Table.Head>Consensus</Table.Head>
							<Table.Head>Note</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each page.units as unit, i (unit.id)}
							{#if headingBefore(page.units, i)}
								<Table.Row>
									<Table.Cell
										colspan={ws.view.fields.length + 5}
										class="font-semibold"
										data-testid="group"
									>
										{ws.view.group_by}: {groupLabel(unit.group)}
									</Table.Cell>
								</Table.Row>
							{/if}
							<Table.Row
								id={`unit-${unit.id}`}
								data-testid="unit"
								data-unit={unit.id}
								class={ws.activeUnit === unit.id ? "bg-accent" : ""}
								onclick={() => (ws.activeUnit = unit.id)}
							>
								<Table.Cell>
									<input
										type="checkbox"
										aria-label={`Select unit ${unit.id}`}
										checked={ws.selection.has(unit.id)}
										onclick={(e) => check(e, unit.id)}
									>
								</Table.Cell>
								{#each ws.view.fields as shown, j (j)}
									<Table.Cell class="max-w-80 align-top"
										><Field {unit} {shown} search={ws.search || null} /></Table.Cell
									>
								{/each}
								<Table.Cell class="align-top" data-testid="my-codes"
									><Chips {ws} codes={unit.codes[me] ?? []} /></Table.Cell
								>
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
									{unit.notes[me] ?? ""}
									{#if unit.discuss.length > 0}
										<span class="block text-amber-700 dark:text-amber-400"
											>discuss ({unit.discuss.length})</span
										>
									{/if}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{/if}
		<div class="flex items-center gap-3 text-sm" data-testid="pager">
			<Button variant="outline" size="sm" onclick={() => ws.turn(-1)} disabled={ws.page === 0}
				>Previous page</Button
			>
			<span>Page {ws.page + 1} of {Math.max(1, page.pages)}</span>
			<Button
				variant="outline"
				size="sm"
				onclick={() => ws.turn(1)}
				disabled={ws.page >= page.pages - 1}
				>Next page</Button
			>
		</div>
	{/if}
{/if}

<Dialog.Root
	open={noteUnit !== null}
	onOpenChange={(open) => {
		if (!open) ws.noteUnit = null;
	}}
>
	<Dialog.Content
		onOpenAutoFocus={(e) => {
			// `n` opens this to write the note: start there, not on the first chip.
			e.preventDefault();
			document.getElementById(`note-${ws.noteUnit}`)?.focus();
		}}
	>
		<Dialog.Header><Dialog.Title>Codes and note</Dialog.Title></Dialog.Header>
		{#if noteUnit}
			<Coding {ws} unit={noteUnit} />
		{/if}
	</Dialog.Content>
</Dialog.Root>
