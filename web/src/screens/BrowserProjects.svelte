<script lang="ts">
	// The projects kept in this browser (SPEC §11): go on with one, download it, or remove it.
	import Ask from "$lib/components/Ask.svelte";
	import ProjectCard from "$lib/components/ProjectCard.svelte";
	import { Button } from "$lib/components/ui/button";
	import {
		downloadOriginal,
		downloadProject,
		type OpenedProject,
		openProject,
		removeProject,
		undownloadedIn,
	} from "$lib/session/projects";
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
				undownloaded: await undownloadedIn(copy),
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
			await downloadProject(copy);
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
				Anyone who uses this browser profile can open them.
			</p>
		</div>
		<ul class="flex flex-col gap-3" aria-label="Projects in this browser">
			{#each copies as copy (copy.projectId)}
				<ProjectCard
					name={label(copy)}
					{copy}
					undownloaded={copy.undownloaded.length > 0}
					{busy}
					onOpen={() => attempt(async () => onOpened(await openProject(copy.projectId)))}
					onDownload={() => save(copy)}
					onDownloadOriginal={(original) => attempt(() => downloadOriginal(copy, original))}
					onRemove={() => (removing = copy)}
				/>
			{/each}
		</ul>
	</section>
{/if}

{#if removing}
	{@const copy = removing}
	<Ask
		title={`Remove "${label(copy)}" from this browser?`}
		yes={copy.undownloaded.length > 0 ? "Remove and lose the changes" : "Remove"}
		dangerous
		onYes={() => remove(copy)}
		onClose={() => (removing = null)}
	>
		{#snippet about()}
			This deletes the copy in this browser. Files you opened or downloaded stay as they are.
		{/snippet}
		{#if copy.undownloaded.length > 0}
			<p class="text-sm font-medium text-destructive" role="alert">
				Changes by {copy.undownloaded.join(", ")} were not downloaded and will be lost. To keep
				them, download the project first.
			</p>
			{#if copy.name !== null}
				<Button class="w-fit" onclick={() => save(copy)}>Download the project</Button>
			{/if}
		{/if}
	</Ask>
{/if}
