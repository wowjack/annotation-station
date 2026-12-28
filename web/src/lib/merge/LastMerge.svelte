<script lang="ts">
	// What came of the last merge, and what one can do next (SPEC §3.9).
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import type { Earlier } from "$lib/session/earlier";
	import { count, moment } from "$lib/text";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";
	import type { Done } from "./stored";

	let {
		ws,
		file,
		done,
		before,
		onGoThrough,
		onUndo,
	}: {
		ws: WorkspaceState;
		file: string;
		done: Done;
		/** The project as it was before, if it is still kept. */
		before: Earlier | null;
		/** Shows where codings that came in differ from others. */
		onGoThrough: () => void;
		onUndo: () => void;
	} = $props();

	/** Of the units that codes came in on, those that are now coded differently. */
	const differing = $derived.by(() => {
		if (ws.merged.length === 0) return 0;
		return ws.app.query({
			query: "compare",
			view: ws.walk.everything,
			scope: { kind: "units", ids: ws.merged },
			show: "disagreements",
			page: 0,
		}).total;
	});
</script>

<Card.Root data-testid="last-merge">
	<Card.Header>
		<Card.Title><h3>Merged {done.from === null ? file : `${done.from}'s file`}</h3></Card.Title>
		<Card.Description>{file}, {moment(done.kept)}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-3">
		<p>
			{count(done.taken, "change")}
			came in{done.left_out > 0 ? `, and ${count(done.left_out, "was", "were")} left out` : ""}.
		</p>
		<div class="flex flex-wrap gap-2">
			{#if differing > 0}
				<Button onclick={onGoThrough}
					>Go through {count(differing, "unit")} coded differently</Button
				>
			{/if}
			<Button
				variant={differing > 0 ? "outline" : "default"}
				onclick={() => ws.app.downloadProject()}
				>Download your project</Button
			>
			{#if before}
				<Button variant="outline" onclick={onUndo}>Undo this merge…</Button>
			{/if}
		</div>
		<p class="text-sm text-muted-foreground">
			Send your project to the others, so that they get what you did and what you decided here.
		</p>
	</Card.Content>
</Card.Root>
