<script lang="ts">
	// A box to write a comment in: a new one, a reply, or an edit (SPEC §4.2). Ctrl+Enter posts
	// it and Escape cancels; codes named as [[name]] are shown as chips below while typing.
	import { Button } from "$lib/components/ui/button";
	import { Textarea } from "$lib/components/ui/textarea";
	import type { Executed } from "$lib/core/types";
	import Rich from "$lib/renderers/Rich.svelte";
	import { references } from "$lib/renderers/references";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		id,
		label,
		submit,
		value = $bindable(""),
		onsubmit,
		oncancel = null,
		focus = false,
	}: {
		ws: WorkspaceState;
		id: string;
		/** What the box is for, read out by screen readers and shown when empty. */
		label: string;
		/** The button that posts it. */
		submit: string;
		value?: string;
		/** Posts the text; `null` if it was refused, which keeps it here. */
		onsubmit: (text: string) => Executed | null;
		oncancel?: (() => void) | null;
		/** Puts the cursor in the box when it appears. */
		focus?: boolean;
	} = $props();

	let box = $state<HTMLTextAreaElement | null>(null);
	const empty = $derived(value.trim() === "");
	const namesCodes = $derived(references(value, ws.codeLookup).some((p) => p.kind === "code"));

	$effect(() => {
		if (focus) box?.focus();
	});

	function post() {
		if (!empty && onsubmit(value)) value = "";
	}
</script>

<div class="flex flex-col gap-1.5">
	<Textarea
		bind:ref={box}
		{id}
		aria-label={label}
		placeholder={label}
		rows={2}
		maxlength={10000}
		bind:value
		onkeydown={(e) => {
			if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
				e.preventDefault();
				post();
			} else if (e.key === "Escape") {
				e.preventDefault();
				if (oncancel) oncancel();
				else e.currentTarget.blur();
			}
		}}
	/>
	{#if namesCodes}
		<p
			class="text-xs whitespace-pre-wrap text-muted-foreground"
			aria-label={`${label}, with its codes`}
			data-testid="comment-preview"
		>
			<Rich text={value} codes={ws.codeLookup} search={null} />
		</p>
	{/if}
	<div class="flex justify-end gap-2">
		{#if oncancel}
			<Button variant="ghost" size="xs" onclick={oncancel}>Cancel</Button>
		{/if}
		<Button size="xs" disabled={empty} onclick={post}>{submit}</Button>
	</div>
</div>
