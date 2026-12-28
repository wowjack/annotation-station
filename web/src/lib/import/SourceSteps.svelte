<script lang="ts" generics="T">
	// The first steps of every import (SPEC §2.1): the file, the importer and its options.
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import Problem from "$lib/components/Problem.svelte";
	import Section from "$lib/components/Section.svelte";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Source } from "./source.svelte";

	let { source, onChosen }: { source: Source<T>; onChosen?: () => void } = $props();

	async function chooseFile(file: File | undefined) {
		await source.chooseFile(file);
		if (source.job) onChosen?.();
	}
</script>

<Section title="1. Source file" class="flex flex-col gap-3">
	{#snippet about()}
		A .csv, .tsv or .xlsx file (CSV and TSV must be UTF-8). It is read here and never uploaded.
	{/snippet}
	<Label for="source-file" class="sr-only">Source file</Label>
	<Input
		id="source-file"
		type="file"
		accept=".csv,.tsv,.xlsx"
		onchange={(e) => chooseFile(e.currentTarget.files?.[0])}
	/>
	<Problem text={source.error} />
</Section>

{#if source.job}
	<Section title="2. Importer">
		{#snippet about()}
			How the rows of {source.fileName} become units.
		{/snippet}
		<fieldset class="flex flex-col gap-3" aria-label="Importer">
			{#each source.candidates as candidate (candidate.id)}
				<label class="flex items-start gap-3">
					<input
						type="radio"
						name="importer"
						value={candidate.id}
						checked={source.importer === candidate.id}
						onchange={() => source.chooseImporter(candidate.id)}
						class="mt-1"
					>
					<span>
						<span class="font-medium">{candidate.label}</span>
						<span class="block text-sm text-muted-foreground">{candidate.description}</span>
					</span>
				</label>
			{:else}
				<p>No importer reads .{source.extension} files.</p>
			{/each}
		</fieldset>
	</Section>
{/if}

{#if source.job && source.importer}
	<Section title="3. Options">
		{#if source.form.error}
			<Problem text={source.form.error} />
		{:else}
			<OptionsForm specs={source.form.result ?? []} bind:value={source.options} />
		{/if}
	</Section>
{/if}
