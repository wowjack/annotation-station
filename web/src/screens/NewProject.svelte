<script lang="ts">
	// The new-project wizard (SPEC §2.1): destination → source file → importer → options →
	// preview → what the columns are for → names. Every answer is checked by the core; the UI never parses a file.
	import { untrack } from "svelte";
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Setup } from "$lib/core/types/Setup";
	import { messageOf } from "$lib/errors";
	import DestinationStep from "$lib/new-project/DestinationStep.svelte";
	import { Destination } from "$lib/new-project/destination.svelte";
	import PreviewTable from "$lib/new-project/PreviewTable.svelte";
	import { Source } from "$lib/new-project/source.svelte";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { begin } from "$lib/session/begin";
	import type { OpenedProject } from "$lib/session/project";
	import SetupForm from "$lib/workspace/components/SetupForm.svelte";

	let {
		onCreated,
		onOpen,
		onCancel,
	}: {
		onCreated: (app: AppSession) => void;
		onOpen: (project: OpenedProject) => void;
		onCancel: () => void;
	} = $props();

	const destination = new Destination();
	const source = new Source();
	/** What the columns of the data are for. */
	let setup = $state<Setup | null>(null);
	let projectName = $state("");
	let yourName = $state("");
	let createError = $state<string | null>(null);
	let creating = $state(false);

	// The setup is about the data's fields: with other fields, it starts over.
	let setupFields = "";
	$effect(() => {
		const result = source.preview.result;
		if (!result) return;
		const fields = JSON.stringify(result.fields);
		untrack(() => {
			if (fields === setupFields) return;
			setupFields = fields;
			setup = result.default_setup;
		});
	});

	const ready = $derived(
		destination.ready &&
			source.preview.result !== null &&
			projectName.trim() !== "" &&
			yourName.trim() !== "" &&
			!creating,
	);

	async function chooseFile(file: File | undefined) {
		await source.chooseFile(file);
		if (source.job && projectName === "") projectName = source.fileName.replace(/\.[^.]+$/, "");
	}

	async function create() {
		if (!setup) return;
		createError = null;
		creating = true;
		try {
			const files = source.files(projectName, $state.snapshot(setup) as Setup);
			const project = await destination.store(files);
			const app = await begin(project, { kind: "new", name: yourName.trim() });
			if (app === null) throw new Error("Could not take the coder lock for the new project.");
			source.free();
			onCreated(app);
		} catch (e) {
			createError = messageOf(e);
		} finally {
			creating = false;
		}
	}
</script>

<main class="mx-auto flex max-w-4xl flex-col gap-6 p-8">
	<header class="flex items-center justify-between">
		<h1 class="text-2xl font-semibold">New project</h1>
		<Button variant="ghost" onclick={onCancel}>Cancel</Button>
	</header>

	<DestinationStep {destination} {onOpen} />

	<Card.Root>
		<Card.Header>
			<Card.Title>2. Source file</Card.Title>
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
				<Card.Title>3. Importer</Card.Title>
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
			<Card.Header><Card.Title>4. Options</Card.Title></Card.Header>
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

		<Card.Root>
			<Card.Header><Card.Title>5. Preview</Card.Title></Card.Header>
			<Card.Content class="flex flex-col gap-3">
				{#if source.preview.error}
					<Alert.Root variant="destructive" role="alert" data-testid="preview-error">
						<Alert.Description>{source.preview.error}</Alert.Description>
					</Alert.Root>
				{:else if source.preview.result}
					<PreviewTable preview={source.preview.result} />
				{/if}
			</Card.Content>
		</Card.Root>

		{#if source.preview.result && setup}
			<Card.Root>
				<Card.Header>
					<Card.Title>6. What the columns are for</Card.Title>
					<Card.Description>
						Which ones group the units, which put them in order, which to show and how, and whether
						one holds codes. This is kept in the project itself, for everybody who opens it, and can
						be changed later.
					</Card.Description>
				</Card.Header>
				<Card.Content class="flex flex-col gap-5 text-sm">
					<SetupForm bind:setup fields={source.preview.result.fields} />
				</Card.Content>
			</Card.Root>
		{/if}

		<Card.Root>
			<Card.Header><Card.Title>7. Names</Card.Title></Card.Header>
			<Card.Content class="flex flex-col gap-4">
				<div class="flex flex-col gap-1.5">
					<Label for="project-name">Project name</Label>
					<Input id="project-name" bind:value={projectName} maxlength={200} />
				</div>
				<div class="flex flex-col gap-1.5">
					<Label for="your-name">Your name</Label>
					<Input id="your-name" bind:value={yourName} maxlength={80} />
					<p class="text-xs text-muted-foreground">Shown to your teammates next to your codes.</p>
				</div>
				{#if createError}
					<Alert.Root variant="destructive" role="alert"
						><Alert.Description>{createError}</Alert.Description></Alert.Root
					>
				{/if}
				<Button class="w-fit" onclick={create} disabled={!ready}>Create project</Button>
			</Card.Content>
		</Card.Root>
	{/if}
</main>
