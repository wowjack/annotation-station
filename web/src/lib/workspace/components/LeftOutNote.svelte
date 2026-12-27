<script lang="ts">
	// How many codings in scope are left out, and whose (SPEC §3.7).
	import { Button } from "$lib/components/ui/button";
	import type { Scope } from "$lib/core/types/Scope";
	import { count } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		scope,
		coders = null,
		onShow,
	}: {
		ws: WorkspaceState;
		scope: Scope;
		/** The coders this is about, if not all. */
		coders?: string[] | null;
		onShow: () => void;
	} = $props();

	const whose = $derived(
		Object.entries(ws.app.query({ query: "left_out_in", scope }).codings)
			.filter(([coder]) => coders === null || coders.includes(coder))
			.map(([coder, codings]) => `${count(codings, "unit")} coded by ${ws.nameOf(coder)}`),
	);
</script>

{#if whose.length > 0}
	<p class="flex flex-wrap items-center gap-2 text-sm" data-testid="left-out-note">
		Left out, so not counted here: {whose.join(", ")}.
		<Button variant="outline" size="xs" onclick={onShow}>Show what is left out</Button>
	</p>
{/if}
