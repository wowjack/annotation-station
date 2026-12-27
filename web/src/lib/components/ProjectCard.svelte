<script lang="ts">
	// A project on the home screen: how far the coding is, in all and for each coder
	// (SPEC §3.1). It is read from the project each time; nothing of it is remembered.
	import type { Snippet } from "svelte";
	import { describeProject } from "$lib/session/project";
	import type { ProjectStore } from "$lib/storage/store";

	let {
		name,
		about,
		store,
		badge,
		actions,
	}: {
		name: string;
		/** Where it is, if its list does not say so. */
		about?: string;
		/** `null` if it cannot be read without asking the user. */
		store: ProjectStore | null;
		badge?: Snippet;
		actions: Snippet;
	} = $props();

	const MAX_CODERS = 8;

	const details = $derived(store && describeProject(store));

	/** Whole percent, where 0 % and 100 % mean none and all. */
	function percent(coded: number, units: number): string {
		if (units === 0 || coded === 0) return "0%";
		const whole = Math.floor((100 * coded) / units);
		return whole === 0 ? "<1%" : `${whole}%`;
	}
	const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { dateStyle: "medium" });
	const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
</script>

{#snippet bar(coded: number, units: number)}
	<span class="h-2 flex-1 overflow-hidden rounded-full bg-muted" aria-hidden="true">
		<span
			class="block h-full rounded-full bg-primary"
			style:width={`${units === 0 ? 0 : (100 * coded) / units}%`}
		></span>
	</span>
{/snippet}

<li
	class="flex flex-col gap-3 rounded-xl border bg-card p-4 text-card-foreground"
	data-testid="project"
>
	<div class="flex flex-wrap items-start gap-x-3 gap-y-2">
		<div class="min-w-0 flex-1">
			<h3 class="flex flex-wrap items-center gap-2 font-medium break-words">
				{name}
				{@render badge?.()}
			</h3>
			{#if about}
				<p class="text-sm text-muted-foreground">{about}</p>
			{/if}
		</div>
		<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>
	</div>
	{#if details === null}
		<p class="text-sm text-muted-foreground">
			Open it to see how far it is: the browser first asks you for access to the folder.
		</p>
	{:else}
		{#await details}
			<p class="text-sm text-muted-foreground">Reading…</p>
		{:then d}
			<div class="flex items-center gap-3 text-sm" data-testid="progress">
				<span class="font-medium">{percent(d.coded, d.units)} coded</span>
				{@render bar(d.coded, d.units)}
				<span class="text-muted-foreground">{d.coded} of {count(d.units, "unit")}</span>
			</div>
			{#if d.coders.length > 0}
				<ul class="grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2" aria-label={`Coders of ${name}`}>
					{#each d.coders.slice(0, MAX_CODERS) as coder (coder.id)}
						<li class="flex items-center gap-2">
							<span class="w-28 truncate" title={coder.name}>{coder.name}</span>
							{@render bar(coder.coded, d.units)}
							<span
								class="w-10 text-right text-muted-foreground"
								title={`${coder.coded} of ${d.units}`}
								>{percent(coder.coded, d.units)}</span
							>
						</li>
					{/each}
				</ul>
				{#if d.coders.length > MAX_CODERS}
					<p class="text-sm text-muted-foreground">
						and {count(d.coders.length - MAX_CODERS, "more coder")}
					</p>
				{/if}
			{:else}
				<p class="text-sm text-muted-foreground">Nobody has joined yet.</p>
			{/if}
			<p class="text-sm text-muted-foreground">
				{count(d.codes, "code")}
				in the codebook · created
				{day(d.created)}
				{#if d.changed !== null}
					· last saved here {day(d.changed)}
				{/if}
			</p>
		{:catch e}
			<p class="text-sm text-destructive" data-testid="unreadable">
				This project cannot be read: {e instanceof Error ? e.message : String(e)}
			</p>
		{/await}
	{/if}
</li>
