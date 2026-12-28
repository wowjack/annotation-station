<script lang="ts">
	// One field of one unit, drawn by the renderer the setup names, or in full instead of what
	// changed in it.
	import type { PageUnit, ShownField } from "$lib/core/types";
	import { type CodeLookup, noCodes } from "$lib/renderers/references";
	import { rendererCore, rendererFor, resolveOptions } from "$lib/renderers/registry";

	let {
		unit,
		shown,
		search,
		codes = noCodes,
		full,
	}: {
		unit: Pick<PageUnit, "id" | "fields" | "prev" | "next">;
		shown: ShownField;
		search: string | null;
		codes?: CodeLookup;
		full: boolean;
	} = $props();
	const r = $derived(rendererFor(full && shown.renderer === "diff-prev" ? "code" : shown.renderer));
</script>

{#if !r.known}
	<div class="text-xs text-warning" data-testid="unknown-renderer">
		Unknown renderer "{shown.renderer}" (from a newer version?): shown as text.
	</div>
{/if}
<r.def.component
	value={unit.fields[shown.field] ?? ""}
	field={shown.field}
	unit={{ id: unit.id, fields: unit.fields }}
	prev={unit.prev}
	next={unit.next}
	options={resolveOptions(r.def.options, shown.options)}
	{search}
	{codes}
	core={rendererCore}
/>
