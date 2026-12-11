<script lang="ts">
	// Open a project file, start a new project, or go on with one (SPEC §3.1,
	// web/ARCHITECTURE.md §7). Project files (.zip) come first; browsers that can work in a
	// folder offer that too.
	import ProjectCard from "$lib/components/ProjectCard.svelte";
	import ThemeSelect from "$lib/components/ThemeSelect.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import { coreVersion, type ProjectFile } from "$lib/core";
	import { type OpenedProject, openProject } from "$lib/session/project";
	import { filesOfBundle, filesOfFolder, importProject } from "$lib/session/working-copy";
	import { canKeepWorkingCopies, canOpenFolders } from "$lib/storage/capabilities";
	import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
	import {
		forgetRecent,
		hasPermission,
		listRecent,
		type RecentProject,
		rememberRecent,
	} from "$lib/storage/recent";
	import BrowserProjects from "./BrowserProjects.svelte";
	import MergeProjects from "./MergeProjects.svelte";

	let { onOpened, onNew }: { onOpened: (project: OpenedProject) => void; onNew: () => void } =
		$props();

	const folders = canOpenFolders();
	/** Whether the browser can keep projects itself; `null` until it has said so. */
	let keeps = $state<boolean | null>(null);
	/** Folders opened before. `store` is null where the browser has to ask for access first. */
	let recent = $state.raw<(RecentProject & { store: DirectoryHandleStore | null })[]>([]);
	let error = $state<string | null>(null);
	let busy = $state(false);
	let merging = $state(false);
	let folderInput = $state<HTMLInputElement | null>(null);
	let bundleInput = $state<HTMLInputElement | null>(null);

	async function listFolders() {
		recent = await Promise.all(
			(await listRecent()).map(async (r) => ({
				...r,
				store: (await hasPermission(r.handle, false))
					? new DirectoryHandleStore(r.handle, "folder")
					: null,
			})),
		);
	}

	$effect(() => {
		void canKeepWorkingCopies().then((able) => (keeps = able));
		if (folders) listFolders().catch(() => (recent = []));
	});

	async function attempt(action: () => Promise<void>) {
		error = null;
		busy = true;
		try {
			await action();
		} catch (e) {
			if (!(e instanceof DOMException && e.name === "AbortError"))
				error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	/** Reads the files chosen in `input`, then clears it so the same choice works again. */
	function bringIn(input: HTMLInputElement, read: (files: File[]) => Promise<ProjectFile[]>) {
		const files = [...(input.files ?? [])];
		input.value = "";
		if (files.length > 0)
			void attempt(async () => onOpened(await importProject(await read(files))));
	}

	async function openFolder(handle: FileSystemDirectoryHandle) {
		const project = await openProject(new DirectoryHandleStore(handle, "folder"));
		await rememberRecent({
			projectId: project.projectId,
			name: project.name,
			handle,
			lastOpened: Date.now(),
		});
		onOpened(project);
	}

	async function pickFolder() {
		const handle = await window.showDirectoryPicker?.({
			id: "annotation-station",
			mode: "readwrite",
		});
		if (handle) await openFolder(handle);
	}

	async function reopen(project: RecentProject) {
		if (!(await hasPermission(project.handle, true)))
			throw new Error(`The browser did not allow access to the folder of "${project.name}".`);
		await openFolder(project.handle);
	}

	async function forget(project: RecentProject) {
		await forgetRecent(project.projectId);
		recent = recent.filter((r) => r.projectId !== project.projectId);
	}
</script>

<main class="mx-auto flex min-h-screen max-w-3xl flex-col gap-6 p-8">
	<header class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">Annotation Station</h1>
		<p class="text-muted-foreground">
			Qualitative coding for small teams. Your project is a file you control.
		</p>
	</header>

	{#if keeps === false && !folders}
		<Alert.Root>
			<Alert.Title>This browser cannot keep projects</Alert.Title>
			<Alert.Description>
				It can neither open folders nor store a private copy. Use Chrome or Edge on a desktop
				computer, or Firefox 111 or Safari 26 or newer, outside a private window.
			</Alert.Description>
		</Alert.Root>
	{:else if keeps !== null}
		<div class="flex flex-col gap-2">
			<div class="flex flex-wrap gap-3">
				{#if keeps}
					<Button onclick={() => bundleInput?.click()} disabled={busy}>Open project (.zip)</Button>
				{/if}
				<Button variant="outline" onclick={onNew} disabled={busy}>New project</Button>
				<Button
					variant="outline"
					onclick={() => (folders ? attempt(pickFolder) : folderInput?.click())}
					disabled={busy}
					>Open project folder</Button
				>
				<Button variant="outline" onclick={() => (merging = true)} disabled={busy}
					>Merge two projects</Button
				>
			</div>
			<p class="text-sm text-muted-foreground">
				{#if keeps}
					A project travels as one .zip file. Opening one keeps a copy in this browser; if the
					project is here already, the work in the file is added to it, and nothing is lost. The
					file stays as it is, and nothing leaves your computer.
				{/if}
				{#if folders}
					In a project folder that your team shares, the app works directly instead, and everyone's
					work appears by itself.
				{:else}
					An unpacked project folder can be opened the same way.
				{/if}
			</p>
			<input
				bind:this={bundleInput}
				id="project-bundle"
				type="file"
				accept=".zip,application/zip"
				class="hidden"
				aria-label="Project file"
				onchange={(e) => bringIn(e.currentTarget, ([file]) => filesOfBundle(file as File))}
			>
			{#if !folders}
				<input
					bind:this={folderInput}
					id="project-folder"
					type="file"
					webkitdirectory
					class="hidden"
					aria-label="Project folder"
					onchange={(e) => bringIn(e.currentTarget, filesOfFolder)}
				>
			{/if}
		</div>
	{/if}

	{#if error}
		<Alert.Root variant="destructive" role="alert">
			<Alert.Title>That did not work</Alert.Title>
			<Alert.Description>{error}</Alert.Description>
		</Alert.Root>
	{/if}

	{#if keeps}
		<BrowserProjects {attempt} {busy} {onOpened} />
	{/if}

	{#if recent.length > 0}
		<section class="flex flex-col gap-3" aria-labelledby="recent-projects">
			<h2 id="recent-projects" class="text-lg font-medium">Project folders</h2>
			<ul class="flex flex-col gap-3" aria-label="Project folders">
				{#each recent as project (project.projectId)}
					<ProjectCard
						name={project.name}
						about={`Folder "${project.handle.name}" · opened ${new Date(project.lastOpened).toLocaleDateString(undefined, { dateStyle: "medium" })}`}
						store={project.store}
					>
						{#snippet actions()}
							<Button
								size="sm"
								onclick={() => attempt(() => reopen(project))}
								disabled={busy}
								aria-label={`Open ${project.name}`}
								>Open</Button
							>
							<Button
								variant="ghost"
								size="sm"
								onclick={() => attempt(() => forget(project))}
								disabled={busy}
								aria-label={`Forget ${project.name}`}
								title="Take it off this list. The folder stays as it is."
								>Forget</Button
							>
						{/snippet}
					</ProjectCard>
				{/each}
			</ul>
		</section>
	{/if}

	{#if merging}
		<MergeProjects onClose={() => (merging = false)} />
	{/if}

	<footer class="mt-auto flex items-center gap-2 text-sm text-muted-foreground">
		Version <Badge variant="secondary" data-testid="core-version">{coreVersion()}</Badge>
		<span class="ml-auto"><ThemeSelect /></span>
	</footer>
</main>
