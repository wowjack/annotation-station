<script lang="ts">
	// One change, and the ways to settle it (SPEC §3.9): take it in or leave it out, or for a
	// conflict what to choose from. A new code or group has ways of its own (`SettleNew`).
	import { Input } from "$lib/components/ui/input";
	import { Textarea } from "$lib/components/ui/textarea";
	import type { ChangeView } from "$lib/core/types/ChangeView";
	import Change from "./Change.svelte";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import { heading, longest, type Option, options } from "./words";

	let { review, view }: { review: Review; view: ChangeView } = $props();

	const about = $derived(view.change);
	const fate = $derived(view.fate);
	/** What the person chose here, though what they wrote so far cannot be taken. */
	let writing = $state(false);
	const chosen = $derived(writing ? "write" : fate.fate);
	const text = $derived(
		fate.fate === "write" ? fate.text : view.mine?.value === "text" ? view.mine.text : "",
	);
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
		writing = choice === "write";
		review.decide(about, choice === "write" ? { choice, text } : { choice });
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
			<div
				class={[
					"flex flex-col gap-1.5 rounded-lg border px-2.5 py-2",
					chosen === option.choice && "border-primary",
				]}
			>
				<label class="flex items-start gap-2">
					<input
						type="radio"
						class="mt-0.5"
						name={JSON.stringify(about)}
						value={option.choice}
						checked={chosen === option.choice}
						onchange={() => choose(option.choice)}
					>
					<span class="flex min-w-0 flex-1 flex-col gap-0.5">
						<span class="font-medium">{option.label}</span>
						{#if option.note}
							<span class="text-muted-foreground">{option.note}</span>
						{/if}
						{#if option.value}
							<Value
								{about}
								value={option.value}
								other={option.choice === "leave" ? view.theirs : view.mine}
							/>
						{/if}
					</span>
				</label>
				{#if option.choice === "write" && chosen === "write"}
					{#if most === 200}
						<Input
							class="h-8"
							maxlength={most}
							aria-label={label}
							value={text}
							onchange={(e) => review.decide(about, { choice: "write", text: e.currentTarget.value })}
						/>
						{#if fate.fate === "open"}
							<p class="text-warning">A name cannot be empty.</p>
						{/if}
					{:else}
						<Textarea
							maxlength={most}
							aria-label={label}
							value={text}
							onchange={(e) => review.decide(about, { choice: "write", text: e.currentTarget.value })}
						/>
					{/if}
				{/if}
			</div>
		{/each}
	{/if}
</Change>
