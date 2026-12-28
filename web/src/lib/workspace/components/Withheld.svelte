<script lang="ts">
	// How much others did on a unit while what they said is withheld (SPEC §4.11), and the way to
	// see it once I have coded the unit.
	import { Button } from "$lib/components/ui/button";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import { count } from "$lib/text";

	let {
		unit,
		brief = false,
		onCompare,
	}: {
		unit: PageUnit;
		/** In a table, where the column says whose. */
		brief?: boolean;
		onCompare: (unit: string) => void;
	} = $props();

	const there = $derived(unit.withheld);
	const said = $derived.by(() => {
		if (!there) return "";
		const much = [
			there.coders > 0 && count(there.coders, "coding"),
			there.comments > 0 && count(there.comments, "comment"),
		];
		const words = much.filter(Boolean).join(", ");
		if (brief || words === "") return words;
		const later = there.comparable ? "" : " You can compare once you have coded this unit.";
		return `By others: ${words}.${later}`;
	});
</script>

{#if there && said !== ""}
	<div class="flex flex-wrap items-center gap-2 text-xs" data-testid="withheld">
		<span class="text-muted-foreground">{said}</span>
		{#if there.comparable}
			<Button
				variant="outline"
				size="xs"
				aria-label={`Compare unit ${unit.id}`}
				onclick={() => onCompare(unit.id)}
				>Compare</Button
			>
		{/if}
	</div>
{/if}
