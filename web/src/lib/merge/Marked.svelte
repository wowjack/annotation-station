<script lang="ts">
	// A text of one copy, with the words marked that the other copy does not have (SPEC §3.9).
	import { diffWords } from "$lib/core";
	import type { DiffPiece } from "$lib/core/types/DiffPiece";

	let {
		text,
		other,
	}: {
		text: string;
		/** `null` if there is nothing to compare it with. */
		other: string | null;
	} = $props();

	const pieces = $derived.by((): DiffPiece[] => {
		const whole = [{ text, differs: false }];
		if (!other) return whole;
		try {
			return diffWords(text, other).old;
		} catch {
			// Too long to be compared.
			return whole;
		}
	});
</script>

<span class="break-words whitespace-pre-wrap"
	>{#each pieces as piece, i (i)}
		{#if piece.differs}
			<mark
				class="rounded-sm bg-amber-500/25 text-inherit underline decoration-dotted underline-offset-4"
				>{piece.text}</mark
			>
		{:else}
			{piece.text}
		{/if}
	{/each}</span
>
