<script lang="ts">
	// The new-project wizard (SPEC §2.1): source file → importer → options → preview → what
	// the columns are for → names. Every answer is checked by the core; the UI never parses a file.
	import { untrack } from "svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Setup } from "$lib/core/types/Setup";
	import { messageOf } from "$lib/errors";
	import Notes from "$lib/import/Notes.svelte";
	import SourceSteps from "$lib/import/SourceSteps.svelte";
	import { Source } from "$lib/import/source.svelte";
	import UnitsTable from "$lib/import/UnitsTable.svelte";
	import { goOnHere } from "$lib/keys";
	import { AppSession } from "$lib/session/app-session.svelte";
	import { entropy, now } from "$lib/session/entropy";
	import { addProject, removeProject } from "$lib/session/projects";
	import SetupForm from "$lib/workspace/components/SetupForm.svelte";

	let { onCreated, onCancel }: { onCreated: (app: AppSession) => void; onCancel: () => void } =
		$props();

	const source = new Source((job, importer, options) => job.preview(importer, options));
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
		source.preview.result !== null &&
			projectName.trim() !== "" &&
			yourName.trim() !== "" &&
			!creating,
	);

	async function create() {
		if (!setup) return;
		createError = null;
		creating = true;
		try {
			const chosen = $state.snapshot(setup) as Setup;
			const files = source.use((job, importer, options) =>
				job.createProject(importer, options, projectName, chosen, now(), entropy()),
			);
			const project = await addProject(files);
			try {
				onCreated(await AppSession.begin(project, { kind: "new", name: yourName.trim() }));
			} catch (e) {
				await project.close();
				await removeProject(project.projectId);
				throw e;
			}
			source.free();
		} catch (e) {
			createError = messageOf(e);
		} finally {
			creating = false;
		}
	}
</script>

<main class="mx-auto flex max-w-4xl flex-col gap-6 p-8">
	<header class="flex flex-col gap-1">
		<div class="flex items-center justify-between">
			<h1 class="text-2xl font-semibold" {@attach goOnHere}>New project</h1>
			<Button variant="ghost" onclick={onCancel}>Cancel</Button>
		</div>
		<p class="text-muted-foreground">
			The project is kept in this browser. Once it is created, you can download it as one .zip file
			to share with your team.
		</p>
	</header>

	<SourceSteps
		{source}
		onChosen={() => {
			if (projectName === "") projectName = source.fileName.replace(/\.[^.]+$/, "");
		}}
	/>

	{#if source.job && source.importer}
		<Card.Root>
			<Card.Header><Card.Title>4. Preview</Card.Title></Card.Header>
			<Card.Content class="flex flex-col gap-3">
				{#if source.preview.error}
					<Alert.Root variant="destructive" role="alert" data-testid="preview-error">
						<Alert.Description>{source.preview.error}</Alert.Description>
					</Alert.Root>
				{:else if source.preview.result}
					{@const { total, fields, units, skipped, warnings } = source.preview.result}
					<p data-testid="preview-total">{total} units, fields: {fields.join(", ")}.</p>
					<Notes {skipped} {warnings} />
					<UnitsTable {fields} {units} label="Preview of the first units" />
				{/if}
			</Card.Content>
		</Card.Root>

		{#if source.preview.result && setup}
			<Card.Root>
				<Card.Header>
					<Card.Title>5. What the columns are for</Card.Title>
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
			<Card.Header><Card.Title>6. Names</Card.Title></Card.Header>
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
