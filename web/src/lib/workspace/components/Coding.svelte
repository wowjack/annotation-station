<script lang="ts">
	// What everyone did with one unit besides its codes, which the codebook shows (SPEC §4.2):
	// flags and notes.
	import { Button } from "$lib/components/ui/button";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import Rich from "$lib/renderers/Rich.svelte";
	import type { WorkspaceState } from "../state.svelte";
	import NoteEditor from "./NoteEditor.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();

	const me = $derived(ws.app.coderId);
	const flagged = $derived(unit.discuss.includes(me));
	const otherFlags = $derived(unit.discuss.filter((c) => c !== me));
	const otherNotes = $derived(Object.entries(unit.notes).filter(([c]) => c !== me));
</script>

<div class="flex flex-col gap-2 text-sm" data-testid="coding">
	<div class="flex flex-wrap items-center gap-2">
		<Button
			variant={flagged ? "default" : "outline"}
			size="xs"
			aria-pressed={flagged}
			onclick={() => ws.run(() => ws.app.execute({ command: "set_discuss", unit: unit.id, on: !flagged }))}
			>Flag</Button
		>
		{#if otherFlags.length > 0}
			<span class="text-xs text-muted-foreground" data-testid="other-flags"
				>Flagged by {otherFlags.map((c) => ws.nameOf(c)).join(", ")}</span
			>
		{/if}
	</div>
	<NoteEditor {ws} unit={unit.id} note={unit.notes[me] ?? ""} />
	{#each otherNotes as [ coder, note ] (coder)}
		<p class="text-xs whitespace-pre-wrap" data-testid="other-note">
			<span class="font-medium">{ws.nameOf(coder)}:</span>
			<Rich text={note} codes={ws.codeLookup} search={null} />
		</p>
	{/each}
</div>
