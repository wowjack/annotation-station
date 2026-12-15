<script lang="ts">
	// Text with the codes it names drawn as chips and search matches marked. Every piece is a
	// text node or a chip; nothing is ever inserted as HTML.
	import CodeChip from "$lib/workspace/components/CodeChip.svelte";
	import { type CodeLookup, marked, references } from "./references";

	let { text, codes, search }: { text: string; codes: CodeLookup; search: string | null } =
		$props();

	const pieces = $derived(marked(references(text, codes), search));
</script>

{#each pieces as piece, i (i)}
	{#if piece.kind === "code"}
		<CodeChip name={piece.name} color={piece.color} inline />
	{:else if piece.match}
		<mark class="rounded-sm bg-yellow-200 text-black">{piece.text}</mark>
	{:else}
		{piece.text}
	{/if}
{/each}
