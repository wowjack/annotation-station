<script lang="ts">
	// The changes of one kind, page by page, and what can be done with all of them (SPEC §3.9).
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import { Button } from "$lib/components/ui/button";
	import Row from "./Row.svelte";
	import type { Review } from "./review.svelte";
	import { SECTIONS } from "./words";

	let { review }: { review: Review } = $props();

	const list = $derived(review.list);
	const title = $derived.by(() => {
		const { show, section } = review.filter;
		if (show === "to_decide") return "To decide";
		if (show === "left_out") return "Left out";
		if (show === "unlike_mine") return "Unlike mine";
		return section === null ? "Everything" : SECTIONS[section];
	});
	const nothing = $derived(
		review.filter.show === "left_out"
			? "Nothing is left out."
			: review.filter.by === null
				? "Nothing here."
				: "Nothing here is by them.",
	);
</script>

<section class="flex h-full flex-col" aria-labelledby="merge-list-title">
	<div class="flex flex-wrap items-center gap-2 border-b px-2 py-1.5 text-sm">
		<h3 id="merge-list-title" class="mr-auto font-semibold">{title}</h3>
		{#if review.forAll}
			<Button variant="outline" size="xs" onclick={() => review.decideAll("take")}
				>Take in all</Button
			>
			<Button variant="outline" size="xs" onclick={() => review.decideAll("leave")}
				>Leave out all</Button
			>
		{/if}
		{#if list.pages > 1}
			<div class="flex items-center gap-1" data-testid="merge-pager">
				<Button
					variant="ghost"
					size="icon-xs"
					aria-label="Previous page"
					onclick={() => review.turn(-1)}
					disabled={list.page === 0}
				>
					<ChevronLeft />
				</Button>
				<span class="text-xs">Page {list.page + 1} of {list.pages}</span>
				<Button
					variant="ghost"
					size="icon-xs"
					aria-label="Next page"
					onclick={() => review.turn(1)}
					disabled={list.page >= list.pages - 1}
				>
					<ChevronRight />
				</Button>
			</div>
		{/if}
	</div>
	<!-- Positioned, so that text for screen readers only is inside it and does not lengthen the page. -->
	<ul
		class="relative flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto p-1"
		data-testid="merge-list"
	>
		{#each list.items as item, i (JSON.stringify(item.about))}
			<Row {review} {item} index={i} />
		{:else}
			<li class="p-2 text-sm text-muted-foreground">{nothing}</li>
		{/each}
	</ul>
</section>
