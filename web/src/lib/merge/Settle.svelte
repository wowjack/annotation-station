<script lang="ts">
	// One change, and the ways to settle it (SPEC §3.9): take it in or leave it out, or for a
	// conflict what to choose from. A new code or group has ways of its own (`SettleNew`).
	import { Input } from "$lib/components/ui/input";
	import { Textarea } from "$lib/components/ui/textarea";
	import type { ChangeView } from "$lib/core/types";
	import Change from "./Change.svelte";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import Way from "./Way.svelte";
	import { heading, longest, type Option, options } from "./words";

	let { review, view }: { review: Review; view: ChangeView } = $props();

	const about = $derived(view.change);
	const fate = $derived(view.fate);
	/** What is in the field for writing it anew, which counts only if it can be taken. */
	let written = $state<string | null>(null);
	/** It can also be decided elsewhere, by a key or for the whole list. */
	const chosen = $derived(fate.fate === "open" && written !== null ? "write" : fate.fate);
	const text = $derived.by(() => {
		if (chosen === "write" && written !== null) return written;
		if (fate.fate === "write") return fate.text;
		return view.mine?.value === "text" ? view.mine.text : "";
	});
	const most = $derived(longest(about) ?? undefined);
	const label = $derived(`${heading(view, review.coders)}, written anew`);

	const ways = $derived(options(view, review.coders));

	/** What my copy says so far, where none of the ways to settle it says that. */
	const soFar = $derived.by(() => {
		const { mine } = view;
		if (mine === null || ways.some((way) => way.value === mine)) return null;
		if (mine.value === "codes")
			return about.about === "coding" && (mine.codes !== null || mine.flag) ? mine : null;
		return mine.value === "comment" && mine.text !== null ? mine : null;
	});

	function choose(choice: Option["choice"]) {
		if (choice === "write") write(text);
		else review.decide(about, { choice });
	}

	function write(text: string) {
		written = text;
		review.write(about, text);
	}
</script>

<Change {review} {view}>
	{#if soFar}
		<div class="flex flex-col">
			<span class="text-xs text-muted-foreground">In your copy so far</span>
			<Value {about} value={soFar} other={view.theirs} />
		</div>
	{/if}
	{#if fate.fate === "shown"}
		{#if view.theirs}
			<div><Value {about} value={view.theirs} other={view.mine} /></div>
		{/if}
		<p class="text-muted-foreground">There is nothing to decide about this.</p>
	{:else}
		{#each ways as option (option.choice)}
			<Way
				{about}
				value={option.choice}
				label={option.label}
				note={option.note}
				chosen={chosen === option.choice}
				onChoose={() => choose(option.choice)}
			>
				{#snippet details()}
					{#if option.value}
						<Value
							{about}
							value={option.value}
							other={option.choice === "leave" ? view.theirs : view.mine}
						/>
					{/if}
				{/snippet}
				{#if option.choice === "write" && chosen === "write"}
					{#if most === 200}
						<Input
							class="h-8"
							maxlength={most}
							aria-label={label}
							value={text}
							oninput={(e) => write(e.currentTarget.value)}
						/>
					{:else}
						<Textarea
							maxlength={most}
							aria-label={label}
							value={text}
							oninput={(e) => write(e.currentTarget.value)}
						/>
					{/if}
					{#if fate.fate === "open"}
						<p class="text-warning" role="status">
							{text.trim() === ""
								? "A name cannot be empty."
								: "This cannot be taken: it is too long, or has invisible control characters in it."}
						</p>
					{/if}
				{/if}
			</Way>
		{/each}
	{/if}
</Change>
