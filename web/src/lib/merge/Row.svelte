<script lang="ts">
	// One thing that is new, in the list: what it is about, what is new, who made it, and what
	// becomes of it (SPEC §3.9).
	import Check from "@lucide/svelte/icons/check";
	import CircleDot from "@lucide/svelte/icons/circle-dot";
	import CircleAlert from "@lucide/svelte/icons/circle-exclamation-point";
	import Equal from "@lucide/svelte/icons/equal";
	import Info from "@lucide/svelte/icons/info";
	import Minus from "@lucide/svelte/icons/minus";
	import type { MergeItem } from "$lib/core/types/MergeItem";
	import NodeChip from "./NodeChip.svelte";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import { happened, makers, OUTCOMES, type Outcome, onLeavingOut, outcome, title } from "./words";

	let { review, item, index }: { review: Review; item: MergeItem; index: number } = $props();

	const ICONS: Record<Outcome, typeof Check> = {
		open: CircleAlert,
		in: Check,
		same: Equal,
		out: Minus,
		some: CircleDot,
		shown: Info,
	};

	const about = $derived(item.about);
	const state = $derived(outcome(item));
	const Icon = $derived(ICONS[state]);
	const shown = $derived(index === review.index);
	/** The codes that came in, or the comment, say more than that something did. */
	const value = $derived.by(() => {
		const theirs = item.changes[0]?.theirs ?? null;
		if (theirs?.value === "codes") return theirs.codes !== null || theirs.flag ? theirs : null;
		return theirs?.value === "comment" && theirs.text !== null ? theirs : null;
	});
	const withheld = $derived(item.changes.some(({ theirs }) => theirs?.value === "withheld"));
	const news = $derived(
		[
			...item.changes.map((change) => happened(change, review.coders)),
			...(withheld ? ["withheld"] : []),
		].join(", "),
	);
	/** The codes or the comment alone would not say that it was left out, and whose it is. */
	const telling = $derived(item.changes.some(onLeavingOut));
</script>

{#if item.changes.length === 0}
	<li
		class="flex px-2 py-1"
		style:padding-left={`${item.depth + 0.5}rem`}
		data-testid="merge-group"
	>
		{#if item.node}
			<NodeChip node={item.node} />
		{/if}
	</li>
{:else}
	<li>
		<button
			type="button"
			class="flex w-full items-start gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted aria-[current=true]:bg-secondary"
			style:padding-left={`${item.depth + 0.5}rem`}
			tabindex={shown ? 0 : -1}
			aria-current={shown}
			data-testid="merge-item"
			data-about={about.about}
			data-outcome={state}
			onclick={() => review.choose(index)}
		>
			<Icon
				class={["mt-0.5 size-4 shrink-0", state === "open" ? "text-warning" : "text-muted-foreground"]}
				aria-hidden="true"
			/>
			<span class="flex min-w-0 flex-1 flex-col gap-0.5">
				{#if item.node}
					<!-- In a tree one sees where it is. -->
					{#if item.depth === 0 && item.place.length > 0}
						<span class="truncate text-xs text-muted-foreground">{item.place.join(" › ")}</span>
					{/if}
					<span class="flex min-w-0 items-center"><NodeChip node={item.node} /></span>
				{:else if item.unit}
					{@const { groups, text, id } = item.unit}
					{#if groups.length > 0}
						<span class="truncate text-xs text-muted-foreground">{groups.join(" › ")}</span>
					{/if}
					<span class="line-clamp-2 break-words">{text || `Unit ${id}`}</span>
				{:else}
					<span class="truncate font-medium">{title(item)}</span>
				{/if}
				{#if !value || telling}
					<span class="break-words text-muted-foreground">{news}</span>
				{/if}
				{#if value}
					<span class="line-clamp-2"><Value {about} {value} /></span>
				{/if}
				{#if item.like && state !== "same"}
					<span class="text-muted-foreground">Like your "{item.like.name}"?</span>
				{/if}
			</span>
			<span class="flex max-w-28 shrink-0 flex-col items-end text-right text-xs">
				<span class="max-w-full truncate text-muted-foreground">{makers(item, review.coders)}</span>
				<span
					class={[
						state === "in" && "sr-only",
						state === "open" ? "text-warning" : "text-muted-foreground",
					]}
					>{OUTCOMES[state]}</span
				>
			</span>
		</button>
	</li>
{/if}
