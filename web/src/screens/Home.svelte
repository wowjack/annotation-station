<script lang="ts">
	import ThemeSelect from "$lib/components/ThemeSelect.svelte";
	// Open a folder, start a new project, or reopen a recent one (web/ARCHITECTURE.md §7).
	import * as Alert from "$lib/components/ui/alert";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { coreVersion } from "$lib/core";
	import { type OpenedProject, openProject } from "$lib/session/project";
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

	let { onOpened, onNew }: { onOpened: (project: OpenedProject) => void; onNew: () => void } =
		$props();

	const folders = canOpenFolders();
	let recent = $state<RecentProject[]>([]);
	let error = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		if (folders)
			listRecent().then(
				(r) => (recent = r),
				() => (recent = []),
			);
	});

	async function open(handle: FileSystemDirectoryHandle) {
		error = null;
		busy = true;
		try {
			const project = await openProject(new DirectoryHandleStore(handle, "folder"));
			await rememberRecent({
				projectId: project.projectId,
				name: project.name,
				handle,
				lastOpened: Date.now(),
			});
			onOpened(project);
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	async function pick() {
		try {
			const handle = await window.showDirectoryPicker?.({
				id: "annotation-station",
				mode: "readwrite",
			});
			if (handle) await open(handle);
		} catch (e) {
			if (!(e instanceof DOMException && e.name === "AbortError")) error = String(e);
		}
	}

	async function reopen(project: RecentProject) {
		error = null;
		if (!(await hasPermission(project.handle, true))) {
			error = `The browser did not allow access to the folder of "${project.name}".`;
			return;
		}
		await open(project.handle);
	}

	async function forget(project: RecentProject) {
		await forgetRecent(project.projectId);
		recent = recent.filter((r) => r.projectId !== project.projectId);
	}
</script>

<main class="mx-auto flex min-h-screen max-w-2xl flex-col gap-6 p-8">
	<header class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">Annotation Station</h1>
		<p class="text-muted-foreground">
			Qualitative coding for small teams. Your project is a folder of files you control.
		</p>
	</header>

	{#if !folders}
		{#await canKeepWorkingCopies() then able}
			{#if able}
				<BrowserProjects {onOpened} {onNew} />
			{:else}
				<Alert.Root>
					<Alert.Title>This browser cannot keep projects</Alert.Title>
					<Alert.Description>
						It can neither open folders nor store a private copy. Use Chrome or Edge on a desktop
						computer, or Firefox 111 or Safari 26 or newer, outside a private window.
					</Alert.Description>
				</Alert.Root>
			{/if}
		{/await}
	{:else}
		<div class="flex flex-wrap gap-3">
			<Button onclick={pick} disabled={busy}>Open project folder</Button>
			<Button variant="outline" onclick={onNew} disabled={busy}>New project</Button>
		</div>
	{/if}

	{#if error}
		<Alert.Root variant="destructive" role="alert">
			<Alert.Title>Could not open the project</Alert.Title>
			<Alert.Description>{error}</Alert.Description>
		</Alert.Root>
	{/if}

	{#if recent.length > 0}
		<Card.Root>
			<Card.Header>
				<Card.Title>Recent projects</Card.Title>
			</Card.Header>
			<Card.Content>
				<ul class="flex flex-col gap-2" aria-label="Recent projects">
					{#each recent as project (project.projectId)}
						<li class="flex items-center justify-between gap-2">
							<Button variant="link" class="px-0" onclick={() => reopen(project)} disabled={busy}
								>{project.name}</Button
							>
							<Button
								variant="ghost"
								size="sm"
								onclick={() => forget(project)}
								aria-label={`Forget ${project.name}`}
								>Forget</Button
							>
						</li>
					{/each}
				</ul>
			</Card.Content>
		</Card.Root>
	{/if}

	<footer class="mt-auto flex items-center gap-2 text-sm text-muted-foreground">
		Version <Badge variant="secondary" data-testid="core-version">{coreVersion()}</Badge>
		<span class="ml-auto"><ThemeSelect /></span>
	</footer>
</main>
