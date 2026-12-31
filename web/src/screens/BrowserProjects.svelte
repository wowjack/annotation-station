<script lang="ts">
	// The projects kept in this browser (SPEC §11): go on with one, download it, or remove it.
	import { untrack } from "svelte";
	import Ask from "$lib/components/Ask.svelte";
	import ProjectCard from "$lib/components/ProjectCard.svelte";
	import { Button } from "$lib/components/ui/button";
	import { isNotFound } from "$lib/errors";
	import {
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
		/** Runs an action of the home screen, which shows what goes wrong; not `asked` for if false. */
		attempt: (action: () => Promise<void>, asked?: boolean) => Promise<void>;
		busy: boolean;
		onOpened: (project: OpenedProject) => void;
	} = $props();

	interface Listed {
		copy: WorkingCopy;
		/** Whose changes are nowhere else; `null` if that cannot be found out. */
		undownloaded: string[] | null;
	}
	let copies = $state.raw<Listed[] | null>(null);
	let removing = $state.raw<Listed | null>(null);

	async function look(copy: WorkingCopy): Promise<Listed[]> {
		try {
			return [{ copy, undownloaded: await undownloadedIn(copy) }];
		} catch (e) {
			// It was removed in another tab meanwhile. If it is only unreadable, its card says so.
			return isNotFound(e) ? [] : [{ copy, undownloaded: null }];
		}
	}

	async function refresh() {
		// What was read of a project already is not read again: nothing here changes it.
		const before = new Map(copies?.map(({ copy }) => [copy.projectId, copy]));
		const found = (await listWorkingCopies()).map((copy) => {
			const known = before.get(copy.projectId);
			return known?.name === copy.name ? known : copy;
		});
		copies = (await Promise.all(found.map(look))).flat();
	}

	$effect(() => {
		void untrack(() => attempt(refresh, false));
	});

	function remove(copy: WorkingCopy) {
		removing = null;
		void attempt(async () => {
			try {
				await removeProject(copy.projectId);
			} finally {
				await refresh();
			}
		});
	}

	function save(copy: WorkingCopy) {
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
		if (copies?.some((c) => c.undownloaded?.length)) e.preventDefault();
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
			{#each copies as { copy, undownloaded } (copy.projectId)}
				<ProjectCard
					name={label(copy)}
					{copy}
					undownloaded={undownloaded !== null && undownloaded.length > 0}
					{busy}
					onOpen={() => attempt(async () => onOpened(await openProject(copy.projectId)))}
					onDownload={() => save(copy)}
					onRemove={() => (removing = { copy, undownloaded })}
				/>
			{/each}
		</ul>
	</section>
{/if}

{#if removing}
	{@const { copy, undownloaded } = removing}
	<Ask
		title={`Remove "${label(copy)}" from this browser?`}
		yes={undownloaded?.length ? "Remove and lose the changes" : "Remove"}
		dangerous
		disabled={busy}
		onYes={() => remove(copy)}
		onClose={() => (removing = null)}
	>
		{#snippet about()}
			This deletes the copy in this browser. Files you opened or downloaded stay as they are.
		{/snippet}
		{#if undownloaded === null}
			<p class="text-sm font-medium text-destructive" role="alert">
				Its files cannot be read now, so there may be changes in it that were not downloaded.
			</p>
		{:else if undownloaded.length > 0}
			<p class="text-sm font-medium text-destructive" role="alert">
				Changes by {undownloaded.join(", ")} were not downloaded and will be lost. To keep them,
				download the project first.
			</p>
			{#if copy.name !== null}
				<Button class="w-fit" disabled={busy} onclick={() => save(copy)}
					>Download the project</Button
				>
			{/if}
		{/if}
	</Ask>
{/if}
