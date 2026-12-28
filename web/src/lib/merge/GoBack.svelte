<script lang="ts">
	// Asks before the project is put back to an earlier state (SPEC §3.10).
	import Ask from "$lib/components/Ask.svelte";
	import { moment } from "$lib/text";

	let {
		to = $bindable(),
		onReturn,
	}: {
		/** When the state was kept that may be gone back to; `null` while nothing is asked. */
		to: number | null;
		onReturn: (at: number) => void;
	} = $props();

	function goBack() {
		const at = to;
		to = null;
		if (at !== null) onReturn(at);
	}
</script>

{#if to !== null}
	<Ask title={`Go back to ${moment(to)}?`} yes="Go back" onYes={goBack} onClose={() => (to = null)}>
		{#snippet about()}
			Everything that was done in this project since then is gone from it, also what you coded. The
			project as it is now is kept among the earlier states, so you can undo this too.
		{/snippet}
	</Ask>
{/if}
