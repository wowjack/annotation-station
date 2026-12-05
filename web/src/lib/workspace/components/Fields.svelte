<script lang="ts">
	// The view's fields of one unit, labeled.
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import type { WorkspaceState } from "../state.svelte";
	import Field from "./Field.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();
</script>

<div class="flex flex-col gap-2">
	{#each ws.view.fields as shown, i (i)}
		<div>
			<div class="text-xs font-medium text-muted-foreground">{shown.field}</div>
			<Field {unit} {shown} search={ws.search || null} />
		</div>
	{/each}
</div>
