<script lang="ts">
	// The coders, what the columns are for, whether units are coded independently (SPEC §4.11),
	// what is left out and where the units come from, and adding more of them (§2.7).
	import { onMount } from "svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import { coreVersion } from "$lib/core";
	import AddUnits from "$lib/import/AddUnits.svelte";
	import { type Added, told } from "$lib/import/added";
	import { focusLost } from "$lib/keys";
	import GoBack from "$lib/merge/GoBack.svelte";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { SETUP_PARTS, setupInWords } from "$lib/setup-words";
	import { count, moment } from "$lib/text";
	import LeaveOut from "$lib/workspace/components/LeaveOut.svelte";
	import LeftOutList from "$lib/workspace/components/LeftOutList.svelte";
	import SetupEditor from "$lib/workspace/components/SetupEditor.svelte";
	import type { Replaced } from "$lib/workspace/start";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let {
		app,
		ws,
		added = null,
		onReplaced,
	}: {
		app: AppSession;
		ws: WorkspaceState;
		/** What was added just now. */
		added?: Added | null;
		/** Runs what replaces the project, and goes on in what comes out. */
		onReplaced: (work: () => Promise<Replaced | null>) => void;
	} = $props();
	const info = $derived(app.query({ query: "project" }));
	const setup = $derived(info.setup);
	let editing = $state(false);
	let adding = $state(false);
	/** When the state was kept that adding units may be undone to. */
	let undoing = $state<number | null>(null);
	let addedNote = $state<HTMLElement | null>(null);
	onMount(() => {
		// Right after adding units, the button for it is gone.
		if (focusLost()) addedNote?.focus();
	});

	/** The parts of the setup that are the same for everybody, not only at the start. */
	const FOR_ALL = ["group_by", "order", "show", "codes"] as const;
	/** The filters everybody starts with, in words. */
	const filters = $derived.by(() => {
		if (!setup.filters?.length) return [];
		const view = { ...ws.walk.everything, filters: setup.filters };
		return app.query({ query: "page", view, page: 0 }).filters;
	});

	const counting = $derived(info.batches.filter((batch) => batch.left_out === null));

	/** Makes a code, at the top level, for every name in the data that no code has. */
	function addUnmatched() {
		ws.run(() => {
			for (const name of info.unmatched_codes)
				app.execute({ command: "create_node", kind: "code", name });
		});
	}
</script>

{#if adding}
	<AddUnits {ws} {onReplaced} onCancel={() => (adding = false)} />
{:else}
	<div class="flex flex-col gap-6">
		{#if ws.merge.error}
			<Alert.Root variant="destructive" role="alert"
				><Alert.Description>{ws.merge.error}</Alert.Description></Alert.Root
			>
		{/if}
		{#if added}
			<Alert.Root
				role="status"
				class="outline-none"
				tabindex={-1}
				data-testid="added"
				bind:ref={addedNote}
			>
				<Alert.Description class="flex flex-wrap items-center gap-2">
					{told(added)}
					<Button variant="outline" size="xs" onclick={() => (undoing = added.kept)}>Undo…</Button>
				</Alert.Description>
			</Alert.Root>
		{/if}
		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{info.name}</h2></Card.Title>
				<Card.Description>{info.units} units · fields: {info.fields.join(", ")}</Card.Description>
			</Card.Header>
			<Card.Content>
				<Table.Root data-testid="coders">
					<Table.Header>
						<Table.Row>
							<Table.Head>Coder</Table.Head>
							<Table.Head>Units coded</Table.Head>
							<Table.Head>Left out</Table.Head>
							<Table.Head><span class="sr-only">Actions</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each info.coders as coder (coder.id)}
							<Table.Row>
								<Table.Cell>{coder.name}{coder.id === app.coderId ? " (you)" : ""}</Table.Cell>
								<Table.Cell>{coder.units_coded}</Table.Cell>
								<Table.Cell>{coder.left_out}</Table.Cell>
								<Table.Cell class="text-right">
									{#if coder.column === null && coder.units_coded > 0}
										{@const mine = coder.id === app.coderId}
										<LeaveOut
											{ws}
											what={{ kind: "coder", coder: coder.id }}
											title={mine ? "Leave out everything you did?" : `Leave out everything ${coder.name} did?`}
											text={`The codes, flags and comments ${mine ? "you" : coder.name} made so far will not be shown, counted or exported. What ${mine ? "you do" : `${coder.name} does`} later counts.`}
											label={`Leave out everything ${coder.name} did…`}
										/>
									{/if}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>What the columns are for</h2></Card.Title>
				<Card.Description>
					Part of the project, the same for everybody.
					{#if info.setup_by && info.setup_t}
						Last changed by {ws.nameOf(info.setup_by)}, {new Date(info.setup_t).toLocaleString()}.
					{/if}
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-1 text-sm" data-testid="setup">
				{#each FOR_ALL as part (part)}
					<p>{SETUP_PARTS[part]}: {setupInWords(part, setup, [])}</p>
				{/each}
				<p>
					Everybody starts with: {setupInWords("layout", setup, [])},
					{setupInWords("filters", setup, filters)}
				</p>
				{#if info.unmatched_codes.length > 0}
					<div class="flex flex-col items-start gap-1 text-warning" data-testid="unmatched">
						<p>In the data, but no code is called that: {info.unmatched_codes.join(", ")}.</p>
						<Button variant="outline" size="xs" onclick={addUnmatched}
							>Add them to the codebook</Button
						>
					</div>
				{/if}
				<Button class="mt-2 w-fit" variant="outline" size="sm" onclick={() => (editing = true)}
					>Change…</Button
				>
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>Coding independently</h2></Card.Title>
				<Card.Description>
					Part of the project, the same for everybody.
					{#if info.independent_decided}
						Last changed by {ws.nameOf(info.independent_decided.by)},
						{moment(info.independent_decided.t)}.
					{/if}
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-2 text-sm">
				<label class="flex items-center gap-2 font-medium">
					<input
						type="checkbox"
						checked={info.independent}
						onchange={(e) => {
							const on = e.currentTarget.checked;
							ws.run(() => app.execute({ command: "set_independent", on }));
						}}
					>
					Units are coded independently
				</label>
				<p class="max-w-prose text-muted-foreground">
					What others said about a unit is then shown to you once you have coded it yourself, in
					Compare: their codes, flags and comments, and the consensus. So agreement says how alike
					you judge on your own. This keeps nothing secret: the project's file holds everything, and
					anyone can turn it off.
				</p>
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>What is left out</h2></Card.Title>
				<Card.Description>
					Not shown, counted or exported, for everybody. It stays in the project's file.
				</Card.Description>
			</Card.Header>
			<Card.Content><LeftOutList {ws} /></Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>Where the units come from</h2></Card.Title>
				<Card.Description>
					Created {new Date(info.created).toLocaleString()} with version {info.app}. This is version
					{coreVersion()}.
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-4 text-sm">
				<Button class="w-fit" variant="outline" size="sm" onclick={() => (adding = true)}
					>Add units from a file…</Button
				>
				{#each info.batches as batch (batch.id)}
					<div class="flex flex-col gap-1" data-testid="batch">
						{#each batch.import.sources as source (source.name)}
							<h3 class="font-medium">{source.name}</h3>
							<p>
								{source.size}
								bytes, modified {new Date(source.modified).toLocaleString()}
							</p>
						{/each}
						<p>{count(batch.units, "unit")}, added {new Date(batch.added).toLocaleString()}</p>
						{#if batch.left_out}
							<p class="text-warning">
								Left out by {ws.nameOf(batch.left_out.by)}, {moment(batch.left_out.t)}
							</p>
						{:else if counting.length > 1}
							<LeaveOut
								{ws}
								what={{ kind: "batch", batch: batch.id }}
								title={`Leave out the ${count(batch.units, "unit")} from ${ws.sourceOf(batch.id)}?`}
								text="They will not be shown, counted or exported, nor will anyone's codes, flags and comments on them."
								label={`Leave out the units from ${ws.sourceOf(batch.id)}…`}
							/>
						{/if}
						<p>Importer: {batch.import.importer}</p>
						{#each Object.entries(batch.import.options) as [ key, value ] (key)}
							<p>{key}: {Array.isArray(value) ? value.join(", ") || "none" : String(value)}</p>
						{/each}
					</div>
				{/each}
			</Card.Content>
		</Card.Root>
	</div>
{/if}

{#if editing}
	<SetupEditor {ws} onClose={() => (editing = false)} />
{/if}
<GoBack bind:to={undoing} onReturn={(at) => onReplaced(() => ws.merge.returnTo(at))} />
