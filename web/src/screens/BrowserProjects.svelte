<script lang="ts">
	// The home screen's projects in Firefox/Safari mode (SPEC §11): open a folder or a
	// bundle into a private working copy, reopen one, or remove it from this browser.
	import * as Alert from "$lib/components/ui/alert";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Dialog from "$lib/components/ui/dialog";
	import type { ProjectFile } from "$lib/core";
	import { undownloadedCoders } from "$lib/session/downloads";
	import { type OpenedProject, openProject } from "$lib/session/project";
	import {
		filesOfBundle,
		filesOfFolder,
		importProject,
		removeProject,
	} from "$lib/session/working-copy";
	import { listWorkingCopies, type WorkingCopy } from "$lib/storage/working-copies";

	let { onOpened, onNew }: { onOpened: (project: OpenedProject) => void; onNew: () => void } =
		$props();

	type Copy = WorkingCopy & { undownloaded: string[] };
	let copies = $state.raw<Copy[]>([]);
	let removing = $state.raw<Copy | null>(null);
	let error = $state<string | null>(null);
	let busy = $state(false);
	let folderInput = $state<HTMLInputElement | null>(null);
	let bundleInput = $state<HTMLInputElement | null>(null);

	async function attempt(action: () => Promise<void>) {
		error = null;
		busy = true;
		try {
			await action();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	async function refresh() {
		copies = await Promise.all(
			(await listWorkingCopies()).map(async (copy) => ({
				...copy,
				undownloaded: await undownloadedCoders(copy.projectId, copy.store),
			})),
		);
	}

	$effect(() => {
		void attempt(refresh);
	});

	/** Reads the files chosen in `input`, then clears it so the same choice works again. */
	function bringIn(input: HTMLInputElement, read: (files: File[]) => Promise<ProjectFile[]>) {
		const files = [...(input.files ?? [])];
		input.value = "";
		if (files.length > 0)
			void attempt(async () => onOpened(await importProject(await read(files))));
	}

	function remove(copy: Copy) {
		removing = null;
		void attempt(async () => {
			try {
				await removeProject(copy.projectId);
			} finally {
				await refresh();
			}
		});
	}

	const label = (copy: WorkingCopy) => copy.name ?? `Unfinished copy (${copy.projectId})`;
</script>

<svelte:window
	onbeforeunload={(e) => {
		if (copies.some((c) => c.undownloaded.length > 0)) e.preventDefault();
	}}
/>

<div class="flex flex-col gap-2">
	<div class="flex flex-wrap gap-3">
		<Button onclick={() => folderInput?.click()} disabled={busy}>Open project folder</Button>
		<Button variant="outline" onclick={() => bundleInput?.click()} disabled={busy}
			>Open project bundle</Button
		>
		<Button variant="outline" onclick={onNew} disabled={busy}>New project</Button>
	</div>
	<p class="text-sm text-muted-foreground">
		This browser cannot work in a folder directly. It reads the folder or bundle (.zip) into a
		private copy and leaves the original as it is; you download your work to share it. The browser
		may call this an upload, but nothing leaves your computer.
	</p>
	<input
		bind:this={folderInput}
		id="project-folder"
		type="file"
		webkitdirectory
		class="hidden"
		aria-label="Project folder"
		onchange={(e) => bringIn(e.currentTarget, filesOfFolder)}
	>
	<input
		bind:this={bundleInput}
		id="project-bundle"
		type="file"
		accept=".zip,application/zip"
		class="hidden"
		aria-label="Project bundle"
		onchange={(e) => bringIn(e.currentTarget, ([file]) => filesOfBundle(file as File))}
	>
</div>

{#if error}
	<Alert.Root variant="destructive" role="alert">
		<Alert.Title>That did not work</Alert.Title>
		<Alert.Description>{error}</Alert.Description>
	</Alert.Root>
{/if}

{#if copies.length > 0}
	<Card.Root>
		<Card.Header>
			<Card.Title>Projects in this browser</Card.Title>
			<Card.Description>
				Anyone who uses this browser profile can open them. Remove them from computers that are not
				yours.
			</Card.Description>
		</Card.Header>
		<Card.Content>
			<ul class="flex flex-col gap-2" aria-label="Projects in this browser">
				{#each copies as copy (copy.projectId)}
					<li class="flex items-center justify-between gap-2">
						<span class="flex items-center gap-2">
							<Button
								variant="link"
								class="px-0"
								onclick={() => attempt(async () => onOpened(await openProject(copy.store)))}
								disabled={busy || copy.name === null}
								>{label(copy)}</Button
							>
							{#if copy.undownloaded.length > 0}
								<Badge variant="secondary">changes not downloaded</Badge>
							{/if}
						</span>
						<Button
							variant="ghost"
							size="sm"
							disabled={busy}
							onclick={() => (removing = copy)}
							aria-label={`Remove ${label(copy)} from this browser`}
							>Remove from this browser</Button
						>
					</li>
				{/each}
			</ul>
		</Card.Content>
	</Card.Root>
{/if}

{#if removing}
	{@const copy = removing}
	<Dialog.Root
		open={true}
		onOpenChange={(shown) => {
			if (!shown) removing = null;
		}}
	>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>Remove "{label(copy)}" from this browser?</Dialog.Title>
				<Dialog.Description>
					This deletes the copy in this browser. The project folder and files you downloaded stay as
					they are.
				</Dialog.Description>
			</Dialog.Header>
			{#if copy.undownloaded.length > 0}
				<p class="text-sm font-medium text-destructive" role="alert">
					Changes by {copy.undownloaded.join(", ")} were not downloaded and will be lost. To keep
					them, open the project and download the coder file first.
				</p>
			{/if}
			<div class="flex gap-2">
				<Button variant="destructive" onclick={() => remove(copy)}
					>{copy.undownloaded.length > 0 ? "Remove and lose the changes" : "Remove"}</Button
				>
				<Button variant="ghost" onclick={() => (removing = null)}>Cancel</Button>
			</div>
		</Dialog.Content>
	</Dialog.Root>
{/if}
