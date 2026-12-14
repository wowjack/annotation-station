<script lang="ts">
	// What everyone did with one unit besides its codes, which the codebook shows (SPEC §4.2):
	// flags and notes, and for the consensus coder, taking a coder's codes as the consensus.
	import { Button } from "$lib/components/ui/button";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";
	import NoteEditor from "./NoteEditor.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();

	const me = $derived(ws.app.coderId);
	const flagged = $derived(unit.discuss.includes(me));
	const otherFlags = $derived(unit.discuss.filter((c) => c !== me));
	const otherNotes = $derived(Object.entries(unit.notes).filter(([c]) => c !== me));
	/** The coders whose codes the consensus coder can take as they are. */
	const coded = $derived(
		ws.consensusCoder ? ws.coders.filter((c) => (unit.codes[c.id] ?? []).length > 0) : [],
	);

	function take(coder: string) {
		ws.run(() => ws.app.execute({ command: "accept_coder", units: [unit.id], coder }));
	}
</script>

<div class="flex flex-col gap-2 text-sm" data-testid="coding">
	{#if coded.length > 0}
		<div class="flex flex-wrap items-center gap-2" data-testid="take-coding">
			{#each coded as coder (coder.id)}
				<Button variant="outline" size="xs" onclick={() => take(coder.id)}
					>Use {coder.name}'s</Button
				>
			{/each}
		</div>
	{/if}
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
			{note}
		</p>
	{/each}
</div>
