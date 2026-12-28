<script lang="ts">
	// The frame of one change: what it is about, who made it, and what stands against it.
	import CircleAlert from "@lucide/svelte/icons/circle-exclamation-point";
	import type { Snippet } from "svelte";
	import type { ChangeView } from "$lib/core/types/ChangeView";
	import { moment } from "$lib/text";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import { heading, reason } from "./words";

	let { review, view, children }: { review: Review; view: ChangeView; children: Snippet } =
		$props();

	const why = $derived(reason(view));
	const who = $derived.by(() => {
		if (view.by === null) return "";
		const { t, by } = view.by;
		return `${by === review.coders.me ? "You" : review.coders.name(by)}, ${moment(t)}`;
	});
</script>

<fieldset
	class="flex min-w-0 flex-col gap-2 text-sm"
	data-testid="change"
	data-about={view.change.about}
	data-fate={view.fate.fate}
>
	<legend class="mb-1 flex w-full flex-wrap items-baseline justify-between gap-x-3">
		<span class="font-medium">{heading(view, review.coders)}</span>
		<span class="text-xs text-muted-foreground" data-testid="made-by">{who}</span>
	</legend>
	{#if why !== null}
		<p
			class={[
				"flex items-start gap-1.5",
				view.fate.fate === "open" ? "text-warning" : "text-muted-foreground",
			]}
			data-testid="why"
		>
			<CircleAlert class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
			<span class="min-w-0">{why}</span>
		</p>
	{/if}
	{#if view.before}
		<div class="flex flex-col" data-testid="before">
			<span class="text-xs text-muted-foreground">Before, in both copies</span>
			<Value about={view.change} value={view.before} />
		</div>
	{/if}
	{@render children()}
</fieldset>
