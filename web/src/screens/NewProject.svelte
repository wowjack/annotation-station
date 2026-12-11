<script lang="ts">
	// The new-project wizard (SPEC §2.1): destination → source file → importer → options →
	// preview → views → names. Every answer is checked by the core; the UI never parses a file.
	import { untrack } from "svelte";
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import * as Table from "$lib/components/ui/table";
	import { CoreError, ImportJob, importers, type Options, type ProjectFile } from "$lib/core";
	import type { ViewDef } from "$lib/core/types/ViewDef";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { begin } from "$lib/session/begin";
	import { entropy, now } from "$lib/session/entropy";
	import {
		checkDestination,
		FolderError,
		type OpenedProject,
		openProject,
		writeNewProject,
	} from "$lib/session/project";
	import { importProject } from "$lib/session/working-copy";
	import { canOpenFolders } from "$lib/storage/capabilities";
	import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
	import { rememberRecent } from "$lib/storage/recent";
	import ViewSettings from "$lib/workspace/components/ViewSettings.svelte";

	let {
		onCreated,
		onOpen,
		onCancel,
	}: {
		onCreated: (app: AppSession) => void;
		onOpen: (project: OpenedProject) => void;
		onCancel: () => void;
	} = $props();

	/** Without folder access the project goes into a private working copy (SPEC §11). */
	const folders = canOpenFolders();
	const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
	const extension = (name: string) => name.split(".").pop()?.toLowerCase() ?? "";

	let destination = $state.raw<DirectoryHandleStore | null>(null);
	let destinationError = $state<FolderError | null>(null);
	let job = $state.raw<ImportJob | null>(null);
	let fileName = $state("");
	let fileError = $state<string | null>(null);
	let importer = $state("");
	let chosen = $state<Options>({});
	/** The views the project comes with; the first is where everybody starts. */
	let views = $state<ViewDef[]>([]);
	/** The one being described. */
	let current = $state(0);
	let projectName = $state("");
	let yourName = $state("");
	let createError = $state<string | null>(null);
	let creating = $state(false);

	const candidates = $derived(
		job ? importers().filter((i) => i.accepts.includes(extension(fileName))) : [],
	);

	const form = $derived.by(() => {
		if (!job || !importer) return { specs: [], error: null };
		try {
			return { specs: job.options(importer, chosen), error: null };
		} catch (e) {
			return { specs: [], error: message(e) };
		}
	});

	const preview = $derived.by(() => {
		if (!job || !importer || form.error) return { result: null, error: null };
		try {
			return { result: job.preview(importer, chosen), error: null };
		} catch (e) {
			return { result: null, error: message(e) };
		}
	});

	// The views are about the data's fields: with other fields, they start over.
	let viewedFields = "";
	$effect(() => {
		const result = preview.result;
		if (!result) return;
		const fields = JSON.stringify(result.fields);
		untrack(() => {
			if (fields === viewedFields) return;
			viewedFields = fields;
			views = [result.default_view];
			current = 0;
		});
	});

	function addView() {
		const from = views[current];
		if (!from) return;
		const copy = $state.snapshot(from) as ViewDef;
		views.push({ ...copy, name: `${copy.name} (copy)` });
		current = views.length - 1;
	}

	function removeView() {
		views.splice(current, 1);
		current = Math.max(0, current - 1);
	}

	const ready = $derived(
		(destination !== null || !folders) &&
			preview.result !== null &&
			projectName.trim() !== "" &&
			yourName.trim() !== "" &&
			!creating,
	);

	async function chooseDestination() {
		destinationError = null;
		try {
			const handle = await window.showDirectoryPicker?.({
				id: "annotation-station-new",
				mode: "readwrite",
			});
			if (!handle) return;
			const store = new DirectoryHandleStore(handle, "folder");
			destination = null;
			await checkDestination(store);
			destination = store;
		} catch (e) {
			if (e instanceof DOMException && e.name === "AbortError") return;
			destinationError = e instanceof FolderError ? e : new FolderError(message(e));
		}
	}

	async function openInstead() {
		try {
			const handle = await window.showDirectoryPicker?.({
				id: "annotation-station-new",
				mode: "readwrite",
			});
			if (handle) onOpen(await openProject(new DirectoryHandleStore(handle, "folder")));
		} catch (e) {
			if (!(e instanceof DOMException && e.name === "AbortError"))
				destinationError = new FolderError(message(e));
		}
	}

	async function chooseFile(event: Event & { currentTarget: HTMLInputElement }) {
		fileError = null;
		job?.free();
		job = null;
		importer = "";
		chosen = {};
		const file = event.currentTarget.files?.[0];
		if (!file) return;
		try {
			const next = new ImportJob();
			next.addFile(file.name, new Uint8Array(await file.arrayBuffer()), file.lastModified);
			fileName = file.name;
			job = next;
			importer = candidates[0]?.id ?? "";
			if (projectName === "") projectName = file.name.replace(/\.[^.]+$/, "");
		} catch (e) {
			fileError = message(e);
		}
	}

	function chooseImporter(id: string) {
		importer = id;
		chosen = {};
	}

	/** Puts the new project's files where the project lives, and opens it. */
	async function store(files: ProjectFile[]): Promise<OpenedProject> {
		if (!folders) return importProject(files);
		if (!destination) throw new FolderError("Choose a folder first.");
		await writeNewProject(destination, files);
		const project = await openProject(destination);
		await rememberRecent({
			projectId: project.projectId,
			name: project.name,
			handle: destination.handle,
			lastOpened: Date.now(),
		});
		return project;
	}

	async function create() {
		if (!job) return;
		createError = null;
		creating = true;
		try {
			const files = job.createProject(
				importer,
				$state.snapshot(chosen),
				projectName,
				$state.snapshot(views) as ViewDef[],
				now(),
				entropy(),
			);
			const project = await store(files);
			const app = await begin(project, { kind: "new", name: yourName.trim() });
			if (app === null) throw new Error("Could not take the coder lock for the new project.");
			job.free();
			onCreated(app);
		} catch (e) {
			createError = e instanceof CoreError || e instanceof FolderError ? e.message : message(e);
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

	<Card.Root>
		<Card.Header>
			<Card.Title>1. Destination</Card.Title>
			<Card.Description>
				{#if folders}
					An empty folder for the project. It is shared with your team however you like.
				{:else}
					The project is kept in this browser. When it is created, you can download it as one file
					to share with your team.
				{/if}
			</Card.Description>
		</Card.Header>
		{#if folders}
			<Card.Content class="flex flex-col gap-3">
				<div class="flex items-center gap-3">
					<Button variant="outline" onclick={chooseDestination}>Choose an empty folder</Button>
					{#if destination}
						<span data-testid="destination">{destination.handle.name}</span>
					{/if}
				</div>
				{#if destinationError}
					<Alert.Root variant="destructive" role="alert">
						<Alert.Description>{destinationError.message}</Alert.Description>
						{#if destinationError.isProject}
							<Button variant="outline" size="sm" class="mt-2 w-fit" onclick={openInstead}
								>Open it instead</Button
							>
						{/if}
					</Alert.Root>
				{/if}
			</Card.Content>
		{/if}
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title>2. Source file</Card.Title>
			<Card.Description
				>A .csv, .tsv or .xlsx file (CSV and TSV must be UTF-8). It is read here and never uploaded.</Card.Description
			>
		</Card.Header>
		<Card.Content class="flex flex-col gap-3">
			<Label for="source-file" class="sr-only">Source file</Label>
			<Input id="source-file" type="file" accept=".csv,.tsv,.xlsx" onchange={chooseFile} />
			{#if fileError}
				<Alert.Root variant="destructive" role="alert"
					><Alert.Description>{fileError}</Alert.Description></Alert.Root
				>
			{/if}
		</Card.Content>
	</Card.Root>

	{#if job}
		<Card.Root>
			<Card.Header>
				<Card.Title>3. Importer</Card.Title>
				<Card.Description>How the rows of {fileName} become units.</Card.Description>
			</Card.Header>
			<Card.Content>
				<fieldset class="flex flex-col gap-3" aria-label="Importer">
					{#each candidates as candidate (candidate.id)}
						<label class="flex items-start gap-3">
							<input
								type="radio"
								name="importer"
								value={candidate.id}
								checked={importer === candidate.id}
								onchange={() => chooseImporter(candidate.id)}
								class="mt-1"
							>
							<span>
								<span class="font-medium">{candidate.label}</span>
								<span class="block text-sm text-muted-foreground">{candidate.description}</span>
							</span>
						</label>
					{:else}
						<p>No importer reads .{extension(fileName)} files.</p>
					{/each}
				</fieldset>
			</Card.Content>
		</Card.Root>
	{/if}

	{#if job && importer}
		<Card.Root>
			<Card.Header><Card.Title>4. Options</Card.Title></Card.Header>
			<Card.Content>
				{#if form.error}
					<Alert.Root variant="destructive" role="alert"
						><Alert.Description>{form.error}</Alert.Description></Alert.Root
					>
				{:else}
					<OptionsForm specs={form.specs} bind:value={chosen} />
				{/if}
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header><Card.Title>5. Preview</Card.Title></Card.Header>
			<Card.Content class="flex flex-col gap-3">
				{#if preview.error}
					<Alert.Root variant="destructive" role="alert" data-testid="preview-error">
						<Alert.Description>{preview.error}</Alert.Description>
					</Alert.Root>
				{:else if preview.result}
					{@const p = preview.result}
					<p data-testid="preview-total">
						{p.total}
						units, fields: {p.fields.join(", ")}.
						{#each p.skipped as s (s.reason)}
							Skipped {s.count} {s.reason}.
						{/each}
					</p>
					{#each p.warnings as warning, i (i)}
						<Alert.Root><Alert.Description>{warning}</Alert.Description></Alert.Root>
					{/each}
					<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrolls by keyboard) -->
					<div
						class="max-h-96 overflow-auto rounded-lg border"
						role="region"
						aria-label="Preview of the first units"
						tabindex="0"
					>
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>Unit id</Table.Head>
									{#each p.fields as field (field)}
										<Table.Head>{field}</Table.Head>
									{/each}
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each p.units as unit (unit.id)}
									<Table.Row>
										<Table.Cell class="font-mono text-xs">{unit.id}</Table.Cell>
										{#each unit.values as value, i (i)}
											<Table.Cell class="max-w-64 truncate whitespace-pre-wrap">{value}</Table.Cell>
										{/each}
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					</div>
				{/if}
			</Card.Content>
		</Card.Root>

		{@const described = views[current]}
		{#if preview.result && described}
			<Card.Root>
				<Card.Header>
					<Card.Title>6. What to look at</Card.Title>
					<Card.Description>
						Which fields matter and how to show them, which ones group the units, and which put them
						in order. This is kept in the project itself, as views: everybody who opens it starts
						with the first one. Views can also be added and changed later.
					</Card.Description>
				</Card.Header>
				<Card.Content class="flex flex-col gap-5 text-sm">
					<div class="flex flex-wrap items-center gap-2">
						<select
							class="h-8 rounded-lg border border-input bg-transparent px-2 text-sm"
							aria-label="View"
							bind:value={current}
						>
							{#each views as view, i (i)}
								<option value={i}>{i + 1}. {view.name}</option>
							{/each}
						</select>
						<Button variant="outline" size="sm" onclick={addView}>Add a view</Button>
						<Button variant="ghost" size="sm" onclick={removeView} disabled={views.length === 1}
							>Remove this view</Button
						>
					</div>
					<div class="flex flex-col gap-1.5">
						<Label for="view-name">View name</Label>
						<Input id="view-name" bind:value={described.name} maxlength={80} />
					</div>
					<ViewSettings
						bind:view={() => described, (view) => (views[current] = view)}
						fields={preview.result.fields}
					/>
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
