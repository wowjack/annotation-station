<script lang="ts">
	// A part of a page, with its title.
	import type { Snippet } from "svelte";
	import * as Card from "$lib/components/ui/card";

	let {
		title,
		about,
		class: className,
		children,
		...rest
	}: {
		title: string | Snippet;
		about?: Snippet;
		class?: string;
		"data-testid"?: string;
		children: Snippet;
	} = $props();
</script>

<Card.Root {...rest}>
	<Card.Header>
		<Card.Title>
			{#if typeof title === "string"}
				<h2>{title}</h2>
			{:else}
				{@render title()}
			{/if}
		</Card.Title>
		{#if about}
			<Card.Description>{@render about()}</Card.Description>
		{/if}
	</Card.Header>
	<Card.Content class={className}>{@render children()}</Card.Content>
</Card.Root>
