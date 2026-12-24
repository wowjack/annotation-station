<script lang="ts">
	// Which units a screen works on (SPEC §7.1, §8.1, §9).
	import type { Scope } from "$lib/core/types/Scope";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		kind = $bindable(),
		onChange,
	}: { ws: WorkspaceState; kind: Scope["kind"]; onChange?: () => void } = $props();
</script>

<div class="flex items-center gap-1.5">
	<label for="scope">Units</label>
	<select id="scope" class="native-select max-w-80" bind:value={kind} onchange={onChange}>
		<option value="all">All units</option>
		<option value="view">{ws.walk.viewLabel}</option>
		<option value="units" disabled={ws.selection.size === 0}>
			Selected units ({ws.selection.size})
		</option>
	</select>
</div>
