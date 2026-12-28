<script lang="ts">
	// The fields shown of one unit, labeled. Short values (a date, a yes or no) share a
	// line, so they do not push the text or code being read down the page.
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { ShownField } from "$lib/core/types/ShownField";
	import type { WorkspaceState } from "../state.svelte";
	import Field from "./Field.svelte";

	let {
		ws,
		unit,
		alone = false,
	}: {
		ws: WorkspaceState;
		unit: Pick<PageUnit, "id" | "fields" | "prev" | "next">;
		/** The unit is not among those walked through: nothing is searched for or beside it. */
		alone?: boolean;
	} = $props();

	/** What is compared with the unit before is shown whole if that is not known. */
	const fields = $derived(
		ws.setup.show.map((f) =>
			alone && f.renderer === "diff-prev" ? { ...f, renderer: "code" } : f,
		),
	);

	const SHORT = 40;
	const short = (shown: ShownField) => {
		const value = unit.fields[shown.field] ?? "";
		return shown.renderer === "text" && value.length <= SHORT && !value.includes("\n");
	};
</script>

<div class="flex flex-wrap gap-x-8 gap-y-2">
	{#each fields as shown, i (i)}
		<div class={short(shown) ? "" : "w-full"}>
			<div class="text-xs font-medium text-muted-foreground">{shown.field}</div>
			<Field {unit} {shown} search={alone ? null : ws.walk.search || null} codes={ws.codeLookup} />
		</div>
	{/each}
</div>
