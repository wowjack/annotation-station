<script lang="ts" generics="T">
	// The first steps of every import (SPEC §2.1): the file, the importer and its options.
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Source } from "./source.svelte";

	let { source, onChosen }: { source: Source<T>; onChosen?: () => void } = $props();

	async function chooseFile(file: File | undefined) {
		await source.chooseFile(file);
		if (source.job) onChosen?.();
	}
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>1. Source file</Card.Title>
		<Card.Description
			>A .csv, .tsv or .xlsx file (CSV and TSV must be UTF-8). It is read here and never uploaded.</Card.Description
		>
	</Card.Header>
	<Card.Content class="flex flex-col gap-3">
		<Label for="source-file" class="sr-only">Source file</Label>
		<Input
			id="source-file"
			type="file"
			accept=".csv,.tsv,.xlsx"
			onchange={(e) => chooseFile(e.currentTarget.files?.[0])}
		/>
		{#if source.error}
			<Alert.Root variant="destructive" role="alert"
				><Alert.Description>{source.error}</Alert.Description></Alert.Root
			>
		{/if}
	</Card.Content>
</Card.Root>

{#if source.job}
	<Card.Root>
		<Card.Header>
			<Card.Title>2. Importer</Card.Title>
			<Card.Description>How the rows of {source.fileName} become units.</Card.Description>
		</Card.Header>
		<Card.Content>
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
		</Card.Content>
	</Card.Root>
{/if}

{#if source.job && source.importer}
	<Card.Root>
		<Card.Header><Card.Title>3. Options</Card.Title></Card.Header>
		<Card.Content>
			{#if source.form.error}
				<Alert.Root variant="destructive" role="alert"
					><Alert.Description>{source.form.error}</Alert.Description></Alert.Root
				>
			{:else}
				<OptionsForm specs={source.form.result ?? []} bind:value={source.options} />
			{/if}
		</Card.Content>
	</Card.Root>
{/if}
