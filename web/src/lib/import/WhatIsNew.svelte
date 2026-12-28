<script lang="ts">
	// What of the units of a file the project has already, what is to become of those, and adding
	// the rest (SPEC §2.7).
	import Marked from "$lib/components/Marked.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import type { Adding } from "$lib/core/types/Adding";
	import type { Addition } from "$lib/core/types/Addition";
	import { count } from "$lib/text";
	import Notes from "./Notes.svelte";
	import UnitsTable from "./UnitsTable.svelte";

	let {
		found,
		error,
		onAdd,
	}: {
		found: Addition;
		/** Why they could not be added. */
		error: string | null;
		/** With how many units come in, and how many get other values. */
		onAdd: (how: Adding, units: number, updated: number) => void;
	} = $props();

	/** The answers; `null` until there is one. */
	let update = $state<boolean | null>(null);
	let repeat = $state<boolean | null>(null);

	const open = $derived(
		(found.changed > 0 && update === null) || (found.repeated > 0 && repeat === null),
	);
	const units = $derived(found.new + (repeat ? found.repeated : 0));
	const updated = $derived(update ? found.changed : 0);
	const action = $derived.by(() => {
		if (updated === 0) return `Add ${count(units, "unit")}`;
		const updates = `pdate ${count(updated, "unit")}`;
		return units === 0 ? `U${updates}` : `Add ${count(units, "unit")} and u${updates}`;
	});

	const are = (n: number) => count(n, "unit is", "units are");
	const quoted = (names: string[]) => names.map((name) => `"${name}"`).join(", ");
	const columns = (names: string[]) =>
		`${names.length === 1 ? "column" : "columns"} ${quoted(names)}`;
	const lines = $derived(
		[
			`${are(found.new)} new.`,
			found.same > 0 && `${are(found.same)} in the project already.`,
			found.left_out > 0 && `${are(found.left_out)} left out in the project. That stays so.`,
			found.missing_fields.length > 0 &&
				`The file does not have the ${columns(found.missing_fields)}. New units have nothing there.`,
			found.new_fields.length > 0 &&
				`The project does not have the ${columns(found.new_fields)} yet. Add the units first, then choose what new columns are for.`,
		].filter((line) => line !== false),
	);
</script>

{#snippet answer(name: string, value: boolean, text: string)}
	<label class="flex items-center gap-2">
		{#if name === "update"}
			<input type="radio" {name} {value} bind:group={update}>
		{:else}
			<input type="radio" {name} {value} bind:group={repeat}>
		{/if}
		{text}
	</label>
{/snippet}

<Card.Root>
	<Card.Header><Card.Title>4. What is new</Card.Title></Card.Header>
	<Card.Content class="flex flex-col gap-4 text-sm">
		<ul class="list-disc pl-5" data-testid="found">
			{#each lines as line (line)}
				<li>{line}</li>
			{/each}
		</ul>
		<Notes skipped={found.skipped} warnings={found.warnings} />

		{#if found.new > 0}
			<UnitsTable fields={found.fields} units={found.units} label="The first new units" />
		{/if}

		{#if found.changed > 0}
			<fieldset class="flex min-w-0 flex-col gap-2" data-testid="changed">
				<legend class="mb-2 font-medium">
					{are(found.changed)}
					in the project with other values. Which ones are to count?
				</legend>
				{@render answer("update", false, "Those in the project")}
				{@render answer("update", true, "Those in the file. Codes, flags and comments stay.")}
				<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrolls by keyboard) -->
				<div
					class="max-h-96 overflow-auto rounded-lg border"
					role="region"
					aria-label="The first units with other values"
					tabindex="0"
				>
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>Unit id</Table.Head>
								<Table.Head>Column</Table.Head>
								<Table.Head>In the project</Table.Head>
								<Table.Head>In the file</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each found.changes as unit (unit.id)}
								{#each unit.fields as { field, mine, theirs } (field)}
									<Table.Row>
										<Table.Cell class="align-top font-mono text-xs">{unit.id}</Table.Cell>
										<Table.Cell class="align-top">{field}</Table.Cell>
										<Table.Cell class="max-w-96 align-top whitespace-normal"
											><Marked text={mine} other={theirs} /></Table.Cell
										>
										<Table.Cell class="max-w-96 align-top whitespace-normal"
											><Marked text={theirs} other={mine} /></Table.Cell
										>
									</Table.Row>
								{/each}
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			</fieldset>
		{/if}

		{#if found.repeated > 0}
			<fieldset class="flex min-w-0 flex-col gap-2" data-testid="repeated">
				<legend class="mb-2 font-medium">
					{count(found.repeated, "unit has", "units have")}
					exactly the values of a unit in the project, but another id. Are these the same?
				</legend>
				{@render answer("repeat", false, "Yes, do not add them again")}
				{@render answer("repeat", true, "No, add them too")}
				<UnitsTable
					fields={found.fields}
					units={found.repeats}
					label="The first units with another id"
				/>
			</fieldset>
		{/if}

		{#if error}
			<Alert.Root variant="destructive" role="alert"
				><Alert.Description>{error}</Alert.Description></Alert.Root
			>
		{/if}
		<div class="flex flex-wrap items-center gap-3">
			<Button
				onclick={() => onAdd({ update: update ?? false, repeat: repeat ?? false }, units, updated)}
				disabled={open || units + updated === 0}
				>{action}</Button
			>
			{#if open}
				<span class="text-muted-foreground">Answer what is asked above first.</span>
			{:else if units + updated === 0}
				<span class="text-muted-foreground">There is nothing to add.</span>
			{/if}
		</div>
	</Card.Content>
</Card.Root>
