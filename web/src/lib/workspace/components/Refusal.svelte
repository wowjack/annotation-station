<script lang="ts">
	// Why the last command was refused, for a dialog: the workspace says it as well, but behind it.
	// What was refused before it opened, or in it, is no news any more once it is open or closed.
	import Problem from "$lib/components/Problem.svelte";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		open = true,
	}: {
		ws: WorkspaceState;
		/** Of a dialog that stays in the page for a moment when it closes: keys act on the screen then. */
		open?: boolean;
	} = $props();

	const clear = () => {
		ws.error = null;
	};
	$effect(() => {
		if (!open) return;
		clear();
		return clear;
	});
</script>

<Problem text={open ? ws.error : null} data-testid="refusal" />
