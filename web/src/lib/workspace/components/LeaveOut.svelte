<script lang="ts">
	// Leaves work or data out for everybody, after saying what that means (SPEC §3.7).
	import Ask from "$lib/components/Ask.svelte";
	import { Button } from "$lib/components/ui/button";
	import type { Work } from "$lib/core/types";
	import type { WorkspaceState } from "../state.svelte";
	import Refusal from "./Refusal.svelte";

	let {
		ws,
		what,
		title,
		text,
		label,
		next,
		size = "xs",
	}: {
		ws: WorkspaceState;
		what: Work;
		title: string;
		/** What will not count. */
		text: string;
		/** The button's name for who cannot see what is beside it. */
		label?: string;
		/** The id of what the keyboard goes on from if the button is gone afterwards. */
		next?: string;
		size?: "xs" | "sm";
	} = $props();

	let asking = $state(false);
	let button = $state<HTMLElement | null>(null);
</script>

<Button variant="ghost" {size} aria-label={label} bind:ref={button} onclick={() => (asking = true)}
	>Leave out…</Button
>
<Ask
	open={asking}
	{title}
	yes="Leave out"
	onYes={() => {
		if (ws.leaveOut(what)) asking = false;
	}}
	onClose={() => (asking = false)}
	onCloseAutoFocus={(e) => {
		if (button?.isConnected || next === undefined) return;
		e.preventDefault();
		document.getElementById(next)?.focus();
	}}
>
	{#snippet about()}
		{text}
		This is so for everybody who gets this project, until somebody brings it back in Project info.
		It all stays in the project's file.
	{/snippet}
	<Refusal {ws} open={asking} />
</Ask>
