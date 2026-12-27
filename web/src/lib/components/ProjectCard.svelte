<script lang="ts">
	// A project on the home screen: how far the coding is, in all and for each coder, and
	// what can be done with it (SPEC §3.1). It is read from the project each time; nothing of
	// it is remembered.
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import { messageOf } from "$lib/errors";
	import { describeProject } from "$lib/session/projects";
	import type { WorkingCopy } from "$lib/storage/working-copies";
	import { count } from "$lib/text";

	let {
		name,
		copy,
		undownloaded,
		busy,
		onOpen,
		onDownload,
		onDownloadOriginal,
		onRemove,
	}: {
		name: string;
		copy: WorkingCopy;
		/** Somebody's work in it is nowhere else. */
		undownloaded: boolean;
		busy: boolean;
		onOpen: () => void;
		onDownload: () => void;
		onDownloadOriginal: (original: WorkingCopy["originals"][number]) => void;
		onRemove: () => void;
	} = $props();

	const MAX_CODERS = 8;

	const details = $derived(describeProject(copy.store));
	/** Not before it has been read: below it says why if it cannot be. */
	let openable = $state(false);
	$effect(() => {
		details.then(
			() => (openable = true),
			() => (openable = false),
		);
	});

	/** Whole percent, where 0 % and 100 % mean none and all. */
	function percent(coded: number, units: number): string {
		if (units === 0 || coded === 0) return "0%";
		const whole = Math.floor((100 * coded) / units);
		return whole === 0 ? "<1%" : `${whole}%`;
	}
	const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { dateStyle: "medium" });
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
		<h3 class="flex min-w-0 flex-1 flex-wrap items-center gap-2 font-medium break-words">
			{name}
			{#if undownloaded}
				<Badge variant="secondary">changes not downloaded</Badge>
			{/if}
		</h3>
		<div class="flex flex-wrap items-center gap-2">
			{#if openable}
				<Button size="sm" onclick={onOpen} disabled={busy} aria-label={`Open ${name}`}>Open</Button>
			{/if}
			{#if copy.name !== null}
				<Button
					variant="outline"
					size="sm"
					onclick={onDownload}
					disabled={busy}
					aria-label={`Download ${name}`}
					title="The whole project as one .zip file"
					>Download</Button
				>
			{/if}
			{#each copy.originals as original (original.version)}
				<Button
					variant="outline"
					size="sm"
					onclick={() => onDownloadOriginal(original)}
					disabled={busy}
					aria-label={`Download ${name} as it was in version ${original.version}`}
					title="The project as it was before version 2.0 changed its files"
					>Download version {original.version}</Button
				>
			{/each}
			<Button
				variant="ghost"
				size="sm"
				onclick={onRemove}
				disabled={busy}
				aria-label={`Remove ${name} from this browser`}
				>Remove</Button
			>
		</div>
	</div>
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
			This project cannot be opened: {messageOf(e)}
		</p>
	{/await}
</li>
