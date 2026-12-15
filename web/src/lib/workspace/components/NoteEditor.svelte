<script lang="ts">
	// My note on a unit. Typing is kept locally and saved as one command when the field
	// loses focus, after a pause, or when the editor goes away; not on every keystroke.
	import { onDestroy } from "svelte";
	import { Textarea } from "$lib/components/ui/textarea";
	import Rich from "$lib/renderers/Rich.svelte";
	import { references } from "$lib/renderers/references";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, unit, note }: { ws: WorkspaceState; unit: string; note: string } = $props();

	let draft = $state("");
	let editing = $state(false);
	/** Typed but not yet saved. */
	let dirty = false;
	let timer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => {
		if (!editing) draft = note;
	});

	/** Whether the note names a code, which is then shown as a chip below it. */
	const namesCodes = $derived(references(draft, ws.codeLookup).some((p) => p.kind === "code"));

	function commit() {
		clearTimeout(timer);
		if (dirty && draft !== note)
			ws.run(() => ws.app.execute({ command: "set_note", unit, text: draft }));
		dirty = false;
	}

	// A dialog closed with Escape, or a page turned, removes the editor: keep what was typed.
	onDestroy(() => {
		if (dirty) commit();
	});
</script>

<Textarea
	id={`note-${unit}`}
	aria-label="My note"
	placeholder="My note"
	rows={2}
	value={draft}
	onfocus={() => (editing = true)}
	oninput={(e) => {
		draft = e.currentTarget.value;
		dirty = true;
		clearTimeout(timer);
		timer = setTimeout(commit, 800);
	}}
	onblur={() => {
		commit();
		editing = false;
	}}
	onkeydown={(e) => {
		if (e.key === "Escape") e.currentTarget.blur();
	}}
/>
{#if namesCodes}
	<p
		class="text-xs whitespace-pre-wrap text-muted-foreground"
		aria-label="My note with its codes"
		data-testid="note-preview"
	>
		<Rich text={draft} codes={ws.codeLookup} search={null} />
	</p>
{/if}
