<script lang="ts">
	// Everyone's codes side by side, and the consensus (SPEC §7). Rows and counts come from
	// the `compare` query; nothing here writes to anybody's own coding.
	import { tick, untrack } from "svelte";
	import Ask from "$lib/components/Ask.svelte";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Table from "$lib/components/ui/table";
	import type { Command, CompareInfo, PageUnit, Show } from "$lib/core/types";
	import { messageOf } from "$lib/errors";
	import { focusLost, goOnHere } from "$lib/keys";
	import { count } from "$lib/text";
	import { toRead } from "$lib/workspace/comments";
	import Chips from "$lib/workspace/components/Chips.svelte";
	import CodebookPicker from "$lib/workspace/components/CodebookPicker.svelte";
	import CodePicker from "$lib/workspace/components/CodePicker.svelte";
	import CommentsDialog from "$lib/workspace/components/CommentsDialog.svelte";
	import Field from "$lib/workspace/components/Field.svelte";
	import FieldName from "$lib/workspace/components/FieldName.svelte";
	import LeftOutNote from "$lib/workspace/components/LeftOutNote.svelte";
	import Refusal from "$lib/workspace/components/Refusal.svelte";
	import ScopePicker from "$lib/workspace/components/ScopePicker.svelte";
	import type { Nothing, ScopeKind, WorkspaceState } from "$lib/workspace/state.svelte";

	let {
		ws,
		about = null,
		onShowLeftOut,
	}: {
		ws: WorkspaceState;
		/** Starts with what is coded differently since the last merge, or with the current unit. */
		about?: "merged" | "current" | null;
		onShowLeftOut: () => void;
	} = $props();

	let scopeKind = $state<ScopeKind>(untrack(() => about ?? "all"));
	let show = $state<Show>(untrack(() => (about === "merged" ? "disagreements" : "all")));
	let page = $state(0);
	let confirming = $state(false);
	let accepted = $state<number | null>(null);
	/** The unit whose consensus the picker edits while it is open. */
	let editing = $state("");
	let picking = $state(false);
	/** The unit whose comments and flags are open. */
	let discussing = $state<string | null>(null);
	let heading = $state<HTMLElement | null>(null);

	const scope = $derived(ws.scope(scopeKind));
	const result = $derived.by((): { info: CompareInfo | null; error: string | null } => {
		try {
			return {
				info: ws.app.query({
					query: "compare",
					view: { ...ws.walk.view, page_size: ws.setup.page_size },
					scope,
					show,
					page,
				}),
				error: null,
			};
		} catch (e) {
			return { info: null, error: messageOf(e) };
		}
	});
	/** One unit, whether or not its row is still listed; `null` if it cannot be shown. */
	function look(unit: string): PageUnit | null {
		try {
			const one = ws.app.query({
				query: "compare",
				view: ws.walk.everything,
				scope: { kind: "units", ids: [unit] },
				show: "all",
				page: 0,
			});
			return one.units[0]?.unit ?? null;
		} catch {
			// The list says why: it asks for the same (`result.error`).
			return null;
		}
	}
	/** The consensus being edited; `null` if none is. */
	const edited = $derived(picking ? (look(editing)?.consensus?.codes ?? null) : null);
	const discussed = $derived(discussing === null ? null : look(discussing));
	const nothing = $derived.by((): Nothing => {
		if (edited === null) return "none";
		return edited.length === 0 ? "all" : "coded";
	});

	const sameCodes = (a: string[], b: string[] | undefined) =>
		b !== undefined && a.length === b.length && a.every((c) => b.includes(c));

	/**
	 * Runs a command from the row at `index`. Under "Unresolved" the row may then leave the
	 * list and take the focused button with it: focus goes to the row now in its place.
	 */
	async function fromRow(index: number, command: Command) {
		ws.execute(command);
		await tick();
		if (!focusLost()) return;
		const rows = document.querySelectorAll("[data-testid=compare-row]");
		(rows[Math.min(index, rows.length - 1)]?.querySelector("button") ?? heading)?.focus();
	}

	/** Why no unit is listed. */
	function none({ in_scope, withheld }: CompareInfo): string {
		if (in_scope === 0) return "No units here.";
		if (withheld === in_scope) return "You have not coded any of these units.";
		const these = withheld > 0 ? "the units that you have coded" : "these units";
		return show === "disagreements"
			? `No disagreements: nobody coded one of ${these} differently from someone else.`
			: `Every one of ${these} has a consensus.`;
	}

	const agree = (codes: string[] | null) =>
		ws.execute({ command: "set_consensus", units: [editing], codes });

	function toggle(code: string) {
		const now = edited ?? [];
		const codes = now.includes(code) ? now.filter((c) => c !== code) : [...now, code];
		// Without its last code there is no consensus any more.
		agree(codes.length > 0 ? codes : null);
	}

	function acceptUnanimous() {
		const done = ws.execute({ command: "accept_unanimous", scope });
		if (!done) return;
		accepted = done.affected;
		confirming = false;
	}
</script>

<div class="flex flex-col gap-3">
	<div class="flex flex-wrap items-center gap-3 text-sm">
		<h2
			class="text-base font-semibold outline-none"
			tabindex="-1"
			bind:this={heading}
			{@attach goOnHere}
		>
			Compare
		</h2>
		<ScopePicker {ws} bind:kind={scopeKind} onChange={() => (page = 0)} />
		<CodebookPicker {ws} onChange={() => (page = 0)} />
		<div class="flex items-center gap-1.5">
			<label for="compare-show">Show</label>
			<select id="compare-show" class="native-select" bind:value={show} onchange={() => (page = 0)}>
				<option value="all">All</option>
				<option value="disagreements">Disagreements</option>
				<option value="unresolved">Unresolved (no consensus)</option>
			</select>
		</div>
		{#if result.info}
			<span class="text-muted-foreground" data-testid="compare-count"
				>{result.info.total}
				of {count(result.info.in_scope, "unit")}</span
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
			>{accepted === null ? "" : `Consensus set for ${count(accepted, "unit")}.`}</span
		>
	</div>

	{#if result.error}
		<p class="text-destructive" role="alert">These units cannot be compared: {result.error}</p>
	{:else if result.info}
		{@const info = result.info}
		{@const listed = info.units.map((row) => row.unit)}
		{#if info.withheld > 0}
			<p class="text-sm" data-testid="not-listed">
				{count(info.withheld, "unit is", "units are")}
				not listed, because units are coded independently and you have not coded
				{info.withheld === 1 ? "it" : "them"}
				yet.
			</p>
		{/if}
		<LeftOutNote {ws} {scope} onShow={onShowLeftOut} />
		{#if info.total === 0}
			<p class="text-muted-foreground" data-testid="no-rows">{none(info)}</p>
		{:else}
			<div class="overflow-x-auto rounded-lg border">
				<Table.Root data-testid="compare">
					<Table.Header>
						<Table.Row>
							<Table.Head><span class="sr-only">Differs</span></Table.Head>
							{#each ws.tableFields as shown, i (i)}
								<Table.Head><FieldName {ws} {shown} /></Table.Head>
							{/each}
							{#each ws.coders as coder (coder.id)}
								<Table.Head data-testid="coder-column"
									>{coder.name}{coder.id === ws.app.coderId ? " (you)" : ""}</Table.Head
								>
							{/each}
							<Table.Head>Consensus</Table.Head>
							<Table.Head>Comments</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each info.units as { unit, disagreement }, i (unit.id)}
							{#if ws.walk.startsGroup(listed, i)}
								<Table.Row>
									<Table.Cell
										colspan={ws.tableFields.length + ws.coders.length + 3}
										class="font-semibold"
										data-testid="group"
									>
										{ws.walk.groupLabel(unit)}
									</Table.Cell>
								</Table.Row>
							{/if}
							<Table.Row
								data-testid="compare-row"
								data-unit={unit.id}
								data-differs={disagreement}
								class={disagreement ? "bg-attention/14" : ""}
							>
								<Table.Cell class="align-top">
									{#if disagreement}
										<Badge variant="outline">Differs</Badge>
									{/if}
								</Table.Cell>
								{#each ws.tableFields as shown, j (j)}
									<Table.Cell class="max-w-80 align-top whitespace-normal">
										<Field
											{unit}
											{shown}
											search={scopeKind === "view" ? ws.walk.search || null : null}
											codes={ws.codeLookup}
											full={ws.fullCode}
										/>
									</Table.Cell>
								{/each}
								{#each ws.coders as coder (coder.id)}
									{@const codes = unit.codes[coder.id]}
									<Table.Cell class="align-top" data-testid="coding" data-coder={coder.id}>
										{#if codes}
											<div class="flex flex-col items-start gap-1">
												<Chips {ws} {codes} />
												<div class="flex flex-wrap gap-1">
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
													{#if coder.column === null}
														<Button
															variant="ghost"
															size="xs"
															aria-label={`Leave out ${coder.name}'s for unit ${unit.id}`}
															title="It will not be shown, counted or exported, for everybody"
															onclick={() =>
																fromRow(i, {
																	command: "leave_out",
																	what: { kind: "codings", coder: coder.id, units: [unit.id] },
																})}
															>Leave out</Button
														>
													{/if}
												</div>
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
														fromRow(i, { command: "set_consensus", units: [unit.id], codes: null })}
													>Clear</Button
												>
											{/if}
										</div>
									</div>
								</Table.Cell>
								{@const said = toRead(unit.comments)}
								<Table.Cell class="align-top" data-testid="discussion">
									<Button
										variant={said ? "outline" : "ghost"}
										size="xs"
										aria-label={`${said ?? "Comment"} on unit ${unit.id}`}
										onclick={() => (discussing = unit.id)}
										>{said ?? "Comment"}</Button
									>
									{#if unit.flagged_by.length > 0}
										<span class="block text-xs text-warning"
											>Flagged by {unit.flagged_by.map((c) => ws.nameOf(c)).join(", ")}</span
										>
									{/if}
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
	states={new Map(edited?.map((c) => [c, "all"]))}
	{nothing}
	onToggle={toggle}
	onNothing={() => agree(edited ? null : [])}
/>

<CommentsDialog {ws} unit={discussed} onClose={() => (discussing = null)} />

<Ask
	open={confirming}
	title="Accept unanimous codings?"
	yes="Accept"
	onYes={acceptUnanimous}
	onClose={() => (confirming = false)}
	onCloseAutoFocus={(e) => {
		// With nothing more to accept, its button is off.
		if (result.info?.unanimous) return;
		e.preventDefault();
		heading?.focus();
	}}
>
	{#snippet about()}
		This sets the consensus of {count(result.info?.unanimous ?? 0, "unit")} among the
		{count((result.info?.in_scope ?? 0) - (result.info?.withheld ?? 0), "unit")}
		compared: those that at least two coders coded, all of them identically. Nobody's own codes
		change.
		{#if result.info?.unanimous_replacing}
			<strong data-testid="replacing"
				>{count(result.info.unanimous_replacing, "unit")}
				of them already
				{result.info.unanimous_replacing === 1 ? "has" : "have"}
				a different consensus, which this replaces.</strong
			>
		{/if}
	{/snippet}
	<Refusal {ws} open={confirming} />
</Ask>
