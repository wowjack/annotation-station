<script lang="ts">
	// Everyone's codes side by side, and the consensus (SPEC §7). Rows and counts come from
	// the `compare` query; nothing here writes to anybody's own coding.
	import { tick } from "svelte";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import * as Table from "$lib/components/ui/table";
	import type { Command } from "$lib/core/types/Command";
	import type { CompareInfo } from "$lib/core/types/CompareInfo";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { Scope } from "$lib/core/types/Scope";
	import type { Show } from "$lib/core/types/Show";
	import Chips from "$lib/workspace/components/Chips.svelte";
	import CodePicker from "$lib/workspace/components/CodePicker.svelte";
	import Field from "$lib/workspace/components/Field.svelte";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	let scopeKind = $state<Scope["kind"]>("all");
	let show = $state<Show>("all");
	let page = $state(0);
	let confirming = $state(false);
	let accepted = $state<number | null>(null);
	/** The unit whose consensus the picker edits while it is open. */
	let editing = $state("");
	let picking = $state(false);

	const scope = $derived<Scope>(
		scopeKind === "view"
			? { kind: "view", view: ws.view, search: ws.search || undefined }
			: scopeKind === "units"
				? { kind: "units", ids: [...ws.selection] }
				: { kind: "all" },
	);
	const result = $derived.by((): { info: CompareInfo | null; error: string | null } => {
		try {
			return {
				info: ws.app.query({ query: "compare", view: ws.view, scope, show, page }),
				error: null,
			};
		} catch (e) {
			return { info: null, error: e instanceof Error ? e.message : String(e) };
		}
	});
	/** The consensus being edited, whether or not its row is still listed. */
	const edited = $derived.by((): string[] => {
		if (!picking) return [];
		const one = ws.app.query({
			query: "compare",
			view: ws.views.default_view,
			scope: { kind: "units", ids: [editing] },
			show: "all",
			page: 0,
		});
		return one.units[0]?.unit.consensus?.codes ?? [];
	});

	const selectClass = "h-8 rounded-lg border border-input bg-transparent px-2 text-sm";
	const units = (n: number) => `${n} ${n === 1 ? "unit" : "units"}`;
	const groupLabel = (g: string | null) => (g?.trim() ? g : "(empty)");
	const sameCodes = (a: string[], b: string[] | undefined) =>
		b !== undefined && a.length === b.length && a.every((c) => b.includes(c));

	/**
	 * Runs a command from the row at `index`. Under "Unresolved" the row may then leave the
	 * list and take the focused button with it: focus goes to the row now in its place.
	 */
	async function fromRow(index: number, command: Command) {
		ws.run(() => ws.app.execute(command));
		await tick();
		if (document.activeElement !== document.body) return;
		const rows = document.querySelectorAll("[data-testid=compare-row]");
		rows[Math.min(index, rows.length - 1)]?.querySelector("button")?.focus();
	}

	function toggle(code: string) {
		const codes = edited.includes(code) ? edited.filter((c) => c !== code) : [...edited, code];
		ws.run(() => ws.app.execute({ command: "set_consensus", units: [editing], codes }));
	}

	function acceptUnanimous() {
		ws.run(() => {
			accepted = ws.app.execute({ command: "accept_unanimous", scope }).affected;
		});
		confirming = false;
	}

	function headingBefore(rows: { unit: PageUnit }[], i: number): boolean {
		return (
			ws.view.group_by !== null && (i === 0 || rows[i - 1]?.unit.group !== rows[i]?.unit.group)
		);
	}
</script>

<div class="flex flex-col gap-3">
	<div class="flex flex-wrap items-center gap-3 text-sm">
		<h2 class="text-base font-semibold">Compare</h2>
		<div class="flex items-center gap-1.5">
			<label for="compare-units">Units</label>
			<select
				id="compare-units"
				class={selectClass}
				bind:value={scopeKind}
				onchange={() => (page = 0)}
			>
				<option value="all">All units</option>
				<option value="view">
					View "{ws.view.name}"{ws.search ? ` matching "${ws.search}"` : ""}
				</option>
				<option value="units" disabled={ws.selection.size === 0}>
					Selected units ({ws.selection.size})
				</option>
			</select>
		</div>
		<div class="flex items-center gap-1.5">
			<label for="compare-show">Show</label>
			<select id="compare-show" class={selectClass} bind:value={show} onchange={() => (page = 0)}>
				<option value="all">All</option>
				<option value="disagreements">Disagreements</option>
				<option value="unresolved">Unresolved (no consensus)</option>
			</select>
		</div>
		{#if result.info}
			<span class="text-muted-foreground" data-testid="compare-count"
				>{result.info.total}
				of {units(result.info.in_scope)}</span
			>
			<Button
				variant="outline"
				size="sm"
				disabled={result.info.unanimous === 0}
				onclick={() => {
					accepted = null;
					confirming = true;
				}}
				>Accept unanimous ({result.info.unanimous})</Button
			>
		{/if}
		<span role="status" data-testid="accepted"
			>{accepted === null ? "" : `Consensus set for ${units(accepted)}.`}</span
		>
	</div>

	{#if result.error}
		<p class="text-destructive" role="alert">These units cannot be compared: {result.error}</p>
	{:else if result.info}
		{@const info = result.info}
		{#if info.total === 0}
			<p class="text-muted-foreground" data-testid="no-rows">
				{info.in_scope === 0
					? "No units here."
					: show === "disagreements"
						? "No disagreements: nobody coded one of these units differently from someone else."
						: "Every one of these units has a consensus."}
			</p>
		{:else}
			<div class="overflow-x-auto rounded-lg border">
				<Table.Root data-testid="compare">
					<Table.Header>
						<Table.Row>
							<Table.Head><span class="sr-only">Differs</span></Table.Head>
							{#each ws.view.fields as shown, i (i)}
								<Table.Head>{shown.field}</Table.Head>
							{/each}
							{#each ws.coders as coder (coder.id)}
								<Table.Head data-testid="coder-column"
									>{coder.name}{coder.id === ws.app.coderId ? " (you)" : ""}</Table.Head
								>
							{/each}
							<Table.Head>Consensus</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each info.units as { unit, disagreement }, i (unit.id)}
							{#if headingBefore(info.units, i)}
								<Table.Row>
									<Table.Cell
										colspan={ws.view.fields.length + ws.coders.length + 2}
										class="font-semibold"
										data-testid="group"
									>
										{ws.view.group_by}: {groupLabel(unit.group)}
									</Table.Cell>
								</Table.Row>
							{/if}
							<Table.Row
								data-testid="compare-row"
								data-unit={unit.id}
								data-differs={disagreement}
								class={disagreement ? "bg-amber-500/10" : ""}
							>
								<Table.Cell class="align-top">
									{#if disagreement}
										<Badge variant="outline">Differs</Badge>
									{/if}
								</Table.Cell>
								{#each ws.view.fields as shown, j (j)}
									<Table.Cell class="max-w-80 align-top whitespace-normal">
										<Field
											{unit}
											{shown}
											search={scopeKind === "view" ? ws.search || null : null}
										/>
									</Table.Cell>
								{/each}
								{#each ws.coders as coder (coder.id)}
									{@const codes = unit.codes[coder.id]}
									<Table.Cell class="align-top" data-testid="coding" data-coder={coder.id}>
										{#if codes}
											<div class="flex flex-col items-start gap-1">
												<Chips {ws} {codes} />
												<Button
													variant="outline"
													size="xs"
													aria-label={`Use ${coder.name}'s for unit ${unit.id}`}
													aria-pressed={sameCodes(codes, unit.consensus?.codes)}
													onclick={() =>
														fromRow(i, {
															command: "accept_coder",
															units: [unit.id],
															coder: coder.id,
														})}
													>Use {coder.name}'s</Button
												>
											</div>
										{:else}
											<span class="text-muted-foreground" title="Not coded">—</span>
										{/if}
									</Table.Cell>
								{/each}
								<Table.Cell class="align-top" data-testid="consensus">
									<div class="flex flex-col items-start gap-1">
										{#if unit.consensus}
											<Chips {ws} codes={unit.consensus.codes} />
											<span class="text-xs text-muted-foreground" data-testid="consensus-by"
												>{ws.setBy(unit.consensus)}</span
											>
										{/if}
										<div class="flex gap-1">
											<Button
												variant="outline"
												size="xs"
												aria-label={`Edit the consensus of unit ${unit.id}`}
												onclick={() => {
 editing = unit.id;
 picking = true;
}}
												>Edit</Button
											>
											{#if unit.consensus}
												<Button
													variant="outline"
													size="xs"
													aria-label={`Clear the consensus of unit ${unit.id}`}
													onclick={() =>
														fromRow(i, { command: "set_consensus", units: [unit.id], codes: [] })}
													>Clear</Button
												>
											{/if}
										</div>
									</div>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
			<div class="flex items-center gap-3 text-sm" data-testid="pager">
				<Button
					variant="outline"
					size="sm"
					onclick={() => (page = info.page - 1)}
					disabled={info.page === 0}
					>Previous page</Button
				>
				<span>Page {info.page + 1} of {info.pages}</span>
				<Button
					variant="outline"
					size="sm"
					onclick={() => (page = info.page + 1)}
					disabled={info.page >= info.pages - 1}
					>Next page</Button
				>
			</div>
		{/if}
	{/if}
</div>

<CodePicker
	{ws}
	bind:open={picking}
	description={`For the consensus of unit ${editing}. Nobody's own codes change.`}
	states={new Map(edited.map((c) => [c, "all"]))}
	onToggle={toggle}
/>

<Dialog.Root bind:open={confirming}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>Accept unanimous codings?</Dialog.Title>
			<Dialog.Description>
				This sets the consensus of {units(result.info?.unanimous ?? 0)} among the
				{units(result.info?.in_scope ?? 0)}
				compared: those that at least two coders coded, all of them identically. Nobody's own codes
				change.
				{#if result.info?.unanimous_replacing}
					<strong data-testid="replacing"
						>{units(result.info.unanimous_replacing)}
						of them already
						{result.info.unanimous_replacing === 1 ? "has" : "have"}
						a different consensus, which this replaces.</strong
					>
				{/if}
			</Dialog.Description>
		</Dialog.Header>
		<div class="flex gap-2">
			<Button onclick={acceptUnanimous}>Accept</Button>
			<Button variant="ghost" onclick={() => (confirming = false)}>Cancel</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
