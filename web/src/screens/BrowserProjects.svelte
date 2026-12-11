<script lang="ts">
	// The projects kept in this browser (SPEC §11): go on with one, download it, or remove it.
	import ProjectCard from "$lib/components/ProjectCard.svelte";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { undownloadedCoders } from "$lib/session/downloads";
	import { type OpenedProject, openProject } from "$lib/session/project";
	import { downloadProject, removeProject } from "$lib/session/working-copy";
	import { listWorkingCopies, type WorkingCopy } from "$lib/storage/working-copies";

	let {
		attempt,
		busy,
		onOpened,
	}: {
		/** Runs an action of the home screen, which shows what goes wrong. */
		attempt: (action: () => Promise<void>) => Promise<void>;
		busy: boolean;
		onOpened: (project: OpenedProject) => void;
	} = $props();

	type Copy = WorkingCopy & { undownloaded: string[] };
	let copies = $state.raw<Copy[] | null>(null);
	let removing = $state.raw<Copy | null>(null);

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

	function save(copy: Copy) {
		removing = null;
		void attempt(async () => {
			await downloadProject(copy.store);
			await refresh();
		});
	}

	const label = (copy: WorkingCopy) => copy.name ?? `Unfinished copy (${copy.projectId})`;
</script>

<svelte:window
	onbeforeunload={(e) => {
		if (copies?.some((c) => c.undownloaded.length > 0)) e.preventDefault();
	}}
/>

{#if copies && copies.length > 0}
	<section class="flex flex-col gap-3" aria-labelledby="browser-projects">
		<div>
			<h2 id="browser-projects" class="text-lg font-medium">Projects in this browser</h2>
			<p class="text-sm text-muted-foreground">
				Anyone who uses this browser profile can open them. Remove them from computers that are not
				yours.
			</p>
		</div>
		<ul class="flex flex-col gap-3" aria-label="Projects in this browser">
			{#each copies as copy (copy.projectId)}
				<ProjectCard name={label(copy)} store={copy.store}>
					{#snippet badge()}
						{#if copy.undownloaded.length > 0}
							<Badge variant="secondary">changes not downloaded</Badge>
						{/if}
					{/snippet}
					{#snippet actions()}
						<Button
							size="sm"
							onclick={() => attempt(async () => onOpened(await openProject(copy.store)))}
							disabled={busy || copy.name === null}
							aria-label={`Open ${label(copy)}`}
							>Open</Button
						>
						<Button
							variant="outline"
							size="sm"
							onclick={() => save(copy)}
							disabled={busy || copy.name === null}
							aria-label={`Download ${label(copy)}`}
							title="The whole project as one .zip file"
							>Download</Button
						>
						<Button
							variant="ghost"
							size="sm"
							disabled={busy}
							onclick={() => (removing = copy)}
							aria-label={`Remove ${label(copy)} from this browser`}
							>Remove</Button
						>
					{/snippet}
				</ProjectCard>
			{/each}
		</ul>
	</section>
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
					This deletes the copy in this browser. Files you opened or downloaded stay as they are.
				</Dialog.Description>
			</Dialog.Header>
			{#if copy.undownloaded.length > 0}
				<p class="text-sm font-medium text-destructive" role="alert">
					Changes by {copy.undownloaded.join(", ")} were not downloaded and will be lost. To keep
					them, download the project first.
				</p>
			{/if}
			<div class="flex flex-wrap gap-2">
				{#if copy.undownloaded.length > 0 && copy.name !== null}
					<Button onclick={() => save(copy)}>Download the project</Button>
				{/if}
				<Button variant="destructive" onclick={() => remove(copy)}
					>{copy.undownloaded.length > 0 ? "Remove and lose the changes" : "Remove"}</Button
				>
				<Button variant="ghost" onclick={() => (removing = null)}>Cancel</Button>
			</div>
		</Dialog.Content>
	</Dialog.Root>
{/if}
