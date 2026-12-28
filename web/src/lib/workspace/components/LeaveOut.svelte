<script lang="ts">
	// Leaves work or data out for everybody, after saying what that means (SPEC §3.7).
	import Ask from "$lib/components/Ask.svelte";
	import { Button } from "$lib/components/ui/button";
	import type { Work } from "$lib/core/types";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		what,
		title,
		text,
		label,
		size = "xs",
	}: {
		ws: WorkspaceState;
		what: Work;
		title: string;
		/** What will not count. */
		text: string;
		/** The button's name for who cannot see what is beside it. */
		label?: string;
		size?: "xs" | "sm";
	} = $props();

	let asking = $state(false);
</script>

<Button variant="ghost" {size} aria-label={label} onclick={() => (asking = true)}
	>Leave out…</Button
>
<Ask
	open={asking}
	{title}
	yes="Leave out"
	onYes={() => {
		ws.leaveOut(what);
		asking = false;
	}}
	onClose={() => (asking = false)}
>
	{#snippet about()}
		{text}
		This is so for everybody who gets this project, until somebody brings it back in Project info.
		It all stays in the project's file.
	{/snippet}
</Ask>
