<script lang="ts">
	// One line of code: its colored tokens if there are any, else the plain text.
	import type { Token } from "./shiki";

	let { text, tokens }: { text: string; tokens: Token[] | undefined } = $props();
</script>

{#if tokens}
	{#each tokens as token, i (i)}
		<span
			class="text-(--light) dark:text-(--dark)"
			style:--light={token.light}
			style:--dark={token.dark}
			>{token.content}</span
		>
	{/each}
{:else}
	{text}
{/if}
