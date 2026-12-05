<script lang="ts">
	// My note on a unit. Typing is kept locally and saved as one command when the field
	// loses focus, after a pause, or when the editor goes away; not on every keystroke.
	import { onDestroy } from "svelte";
	import { Textarea } from "$lib/components/ui/textarea";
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
