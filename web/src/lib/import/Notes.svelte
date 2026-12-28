<script lang="ts">
	// What an import leaves out of the units, and what one should know about it.
	import * as Alert from "$lib/components/ui/alert";
	import type { Skipped } from "$lib/core/types/Skipped";

	let { skipped, warnings }: { skipped: Skipped[]; warnings: string[] } = $props();
</script>

{#if skipped.length > 0}
	<p>{skipped.map((s) => `Skipped ${s.reason}: ${s.count}.`).join(" ")}</p>
{/if}
{#each warnings as warning, i (i)}
	<Alert.Root><Alert.Description>{warning}</Alert.Description></Alert.Root>
{/each}
