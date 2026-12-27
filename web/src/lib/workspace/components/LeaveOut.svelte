<script lang="ts">
	// Leaves work or data out for everybody, after saying what that means (SPEC §3.7).
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import type { Work } from "$lib/core/types/Work";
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
<Dialog.Root bind:open={asking}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
			<Dialog.Description>
				{text}
				This is so for everybody who gets this project, until somebody brings it back in Project
				info. It all stays in the project's file.
			</Dialog.Description>
		</Dialog.Header>
		<div class="flex gap-2">
			<Button
				onclick={() => {
					ws.leaveOut(what);
					asking = false;
				}}
				>Leave out</Button
			>
			<Button variant="ghost" onclick={() => (asking = false)}>Cancel</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
