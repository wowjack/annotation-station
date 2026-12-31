<script lang="ts">
	// The new-project wizard (SPEC §2.1): source file → importer → options → preview → what
	// the columns are for → names. Every answer is checked by the core; the UI never parses a file.
	import { onMount, untrack } from "svelte";
	import Problem from "$lib/components/Problem.svelte";
	import Section from "$lib/components/Section.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Setup } from "$lib/core/types";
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
	onMount(() => () => source.free());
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
			<!-- A project that is being made opens once it is there. -->
			<Button variant="ghost" onclick={onCancel} disabled={creating}>Cancel</Button>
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
		<Section title="4. Preview" class="flex flex-col gap-3">
			{#if source.preview.error}
				<Problem data-testid="preview-error" text={source.preview.error} />
			{:else if source.preview.result}
				{@const { total, fields, units, skipped, warnings } = source.preview.result}
				<p data-testid="preview-total">{total} units, fields: {fields.join(", ")}.</p>
				<Notes {skipped} {warnings} />
				<UnitsTable {fields} {units} label="Preview of the first units" />
			{/if}
		</Section>

		{#if source.preview.result && setup}
			<Section title="5. What the columns are for" class="flex flex-col gap-5 text-sm">
				{#snippet about()}
					Which ones group the units, which put them in order, which to show and how, and whether
					one holds codes. This is kept in the project itself, for everybody who opens it, and can
					be changed later.
				{/snippet}
				<SetupForm bind:setup fields={source.preview.result.fields} />
			</Section>
		{/if}

		<Section title="6. Names" class="flex flex-col gap-4">
			<div class="flex flex-col gap-1.5">
				<Label for="project-name">Project name</Label>
				<Input id="project-name" bind:value={projectName} maxlength={200} />
			</div>
			<div class="flex flex-col gap-1.5">
				<Label for="your-name">Your name</Label>
				<Input id="your-name" bind:value={yourName} maxlength={80} />
				<p class="text-xs text-muted-foreground">Shown to your teammates next to your codes.</p>
			</div>
			<Problem text={createError} />
			<Button class="w-fit" onclick={create} disabled={!ready}>Create project</Button>
		</Section>
	{/if}
</main>
