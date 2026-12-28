<script lang="ts">
	// One way to settle a change, chosen with a radio button, and what comes with it.
	import type { Snippet } from "svelte";
	import type { About } from "$lib/core/types";

	let {
		about,
		value,
		label,
		note = null,
		chosen,
		onChoose,
		details,
		children,
	}: {
		about: About;
		value: string;
		label: string;
		note?: string | null;
		chosen: boolean;
		onChoose: () => void;
		/** Belongs to the label. */
		details?: Snippet;
		/** Fields of its own. */
		children?: Snippet;
	} = $props();
</script>

<div class={["flex flex-col gap-2 rounded-lg border px-2.5 py-2", chosen && "border-primary"]}>
	<label class="flex items-start gap-2">
		<input
			type="radio"
			class="mt-0.5"
			name={JSON.stringify(about)}
			{value}
			checked={chosen}
			onchange={onChoose}
		>
		<span class="flex min-w-0 flex-1 flex-col gap-0.5">
			<span class="font-medium">{label}</span>
			{#if note}
				<span class="text-muted-foreground">{note}</span>
			{/if}
			{@render details?.()}
		</span>
	</label>
	{@render children?.()}
</div>
