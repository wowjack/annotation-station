<script lang="ts">
	// What everyone did with one unit: my codes (removable), the others' codes, the
	// consensus, discuss flags and notes (SPEC §4.2).
	import { Button } from "$lib/components/ui/button";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";
	import Chips from "./Chips.svelte";
	import NoteEditor from "./NoteEditor.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();

	const me = $derived(ws.app.coderId);
	const mine = $derived(unit.codes[me] ?? []);
	const others = $derived(Object.entries(unit.codes).filter(([c]) => c !== me));
	const flagged = $derived(unit.discuss.includes(me));
	const otherFlags = $derived(unit.discuss.filter((c) => c !== me));
	const otherNotes = $derived(Object.entries(unit.notes).filter(([c]) => c !== me));

	function remove(code: string) {
		ws.run(() =>
			ws.app.execute({ command: "set_codes", units: [unit.id], add: [], remove: [code] }),
		);
	}
</script>

<div class="flex flex-col gap-2 text-sm" data-testid="coding">
	<div class="flex flex-wrap items-center gap-2" data-testid="my-codes">
		<span class="text-xs font-medium text-muted-foreground">My codes</span>
		<Chips {ws} codes={mine} onRemove={remove} />
		<Button
			variant="outline"
			size="xs"
			onclick={() => {
				ws.activeUnit = unit.id;
				ws.pickerOpen = true;
			}}
			aria-label="Add a code"
			>+</Button
		>
	</div>
	{#each others as [ coder, codes ] (coder)}
		<div class="flex flex-wrap items-center gap-2" data-testid="other-codes">
			<span class="text-xs text-muted-foreground">{ws.nameOf(coder)}</span>
			<Chips {ws} {codes} />
		</div>
	{/each}
	{#if unit.consensus}
		<div class="flex flex-wrap items-center gap-2" data-testid="consensus">
			<span class="text-xs font-medium text-muted-foreground">Consensus</span>
			<Chips {ws} codes={unit.consensus.codes} />
			<span class="text-xs text-muted-foreground" data-testid="consensus-by"
				>{ws.setBy(unit.consensus)}</span
			>
		</div>
	{/if}
	<div class="flex flex-wrap items-center gap-2">
		<Button
			variant={flagged ? "default" : "outline"}
			size="xs"
			aria-pressed={flagged}
			onclick={() => ws.run(() => ws.app.execute({ command: "set_discuss", unit: unit.id, on: !flagged }))}
			>Discuss</Button
		>
		{#if otherFlags.length > 0}
			<span class="text-xs text-muted-foreground"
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
