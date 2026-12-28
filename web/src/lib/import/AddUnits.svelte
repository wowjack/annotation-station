<script lang="ts">
	// Adding the units of a file to the project (SPEC §2.7).
	import { onMount, untrack } from "svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import type { Adding } from "$lib/core/types/Adding";
	import { goOnHere } from "$lib/keys";
	import { entropy, now } from "$lib/session/entropy";
	import type { Replaced } from "$lib/workspace/start";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";
	import SourceSteps from "./SourceSteps.svelte";
	import { Source } from "./source.svelte";
	import WhatIsNew from "./WhatIsNew.svelte";

	let {
		ws,
		onReplaced,
		onCancel,
	}: {
		ws: WorkspaceState;
		/** Runs what replaces the project, and goes on in what comes out. */
		onReplaced: (work: () => Promise<Replaced | null>) => void;
		onCancel: () => void;
	} = $props();

	const { app, merge } = untrack(() => ws);
	const { session } = app.project;
	const last = session.query({ query: "project" }).batches.at(-1);
	const source = new Source(
		(job, importer, options) => job.compare(session, importer, options),
		last?.import,
	);

	onMount(() => () => {
		merge.leave();
		source.free();
	});

	function add(how: Adding, units: number, updated: number) {
		const { fileName: file } = source;
		const work = async () => {
			const files = source.use((job, importer, options) =>
				job.addTo(session, importer, options, how, now(), entropy()),
			);
			const { project, kept } = await app.addUnits(files, file);
			return { project, added: { file, units, updated, kept } };
		};
		onReplaced(() => merge.replace("Adding units…", work));
	}
</script>

<div class="flex flex-col gap-6">
	<header class="flex flex-col gap-1">
		<div class="flex items-center justify-between gap-2">
			<h2 class="text-xl font-semibold" {@attach goOnHere}>Add units from a file</h2>
			<Button variant="ghost" onclick={onCancel}>Cancel</Button>
		</div>
		<p class="text-muted-foreground">
			For more data, or for corrected values. Nothing changes before you confirm at the end. The
			others get the units when they merge your project.
		</p>
	</header>

	<SourceSteps {source} />

	{#if source.preview.error}
		<Alert.Root variant="destructive" role="alert" data-testid="preview-error">
			<Alert.Description>{source.preview.error}</Alert.Description>
		</Alert.Root>
	{:else if source.preview.result}
		<!-- What was answered about other units says nothing about these. -->
		{#key source.preview.result}
			<WhatIsNew found={source.preview.result} error={merge.error} onAdd={add} />
		{/key}
	{/if}
</div>
