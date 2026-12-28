<script lang="ts">
	// Merging somebody's project file (SPEC §3.9): choosing it, going through what is new, and
	// what came of it.
	import { onMount, tick } from "svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import * as Resizable from "$lib/components/ui/resizable";
	import { dialogOpen, focusLost, goOnHere, isForField } from "$lib/keys";
	import Details from "$lib/merge/Details.svelte";
	import EarlierStates from "$lib/merge/EarlierStates.svelte";
	import GoBack from "$lib/merge/GoBack.svelte";
	import Kinds from "$lib/merge/Kinds.svelte";
	import LastMerge from "$lib/merge/LastMerge.svelte";
	import List from "$lib/merge/List.svelte";
	import { listed } from "$lib/merge/words";
	import { count, moment } from "$lib/text";
	import type { Replaced } from "$lib/workspace/start";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let {
		ws,
		onFiles,
		onReplaced,
		onLater,
		onGoThrough,
		onRecheck,
	}: {
		ws: WorkspaceState;
		/** Files were chosen to be merged. */
		onFiles: (files: File[]) => void;
		/** Runs what replaces the project, and goes on in what comes out. */
		onReplaced: (work: () => Promise<Replaced | null>) => void;
		/** Back to the units; everything here is kept. */
		onLater: () => void;
		/** Shows where codings that came in differ from others. */
		onGoThrough: () => void;
		/** Shows the units that I coded before I knew of a change. */
		onRecheck: () => void;
	} = $props();

	const merge = $derived(ws.merge);
	const review = $derived(merge.review);
	const overview = $derived(review?.overview ?? null);
	const from = $derived.by(() => {
		if (!review?.overview.by) return null;
		const { by } = review.overview;
		return by === ws.app.coderId ? "you" : review.coders.name(by);
	});
	const comingIn = $derived(
		overview ? overview.all.changes - overview.all.open - overview.all.left_out : 0,
	);

	let fileInput = $state<HTMLInputElement | null>(null);
	let discarding = $state(false);
	let returning = $state<number | null>(null);
	/** Of the page for choosing a file. */
	let title = $state<HTMLElement | null>(null);

	/** For when there may be neither a file to go through nor a merge to tell about. */
	async function goOnFromTitle() {
		await tick();
		if (title) goOnHere(title);
	}

	onMount(() => {
		void merge.look().then(goOnFromTitle);
		return () => merge.leave();
	});

	function takeFiles(input: HTMLInputElement) {
		const files = [...(input.files ?? [])];
		// The same choice has to work again.
		input.value = "";
		onFiles(files);
	}

	/** Puts the focus on something, and all of it on the screen, which not every browser does. */
	function goTo(selector: string) {
		const element = document.querySelector<HTMLElement>(selector);
		element?.focus();
		element?.scrollIntoView({ block: "nearest" });
	}

	/** Goes to the change that is shown in full. */
	async function focusRow() {
		await tick();
		goTo("[data-testid=merge-item][aria-current=true]");
	}

	$effect(() => {
		// The button that the file was chosen with is gone.
		if (review && focusLost()) void focusRow();
	});

	async function decide(choice: "take" | "leave") {
		if (!review?.item) return;
		review.decideItem(review.item, choice);
		await tick();
		// What had the focus can be gone from the list.
		if (focusLost()) await focusRow();
	}

	function keydown(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey || !review || dialogOpen()) return;
		if (isForField(e) && e.key !== "Escape") return;
		switch (e.key) {
			case "ArrowDown":
				review.move(1);
				void focusRow();
				break;
			case "ArrowUp":
				review.move(-1);
				void focusRow();
				break;
			case "ArrowRight":
			case "j":
				review.turn(1);
				void focusRow();
				break;
			case "ArrowLeft":
			case "k":
				review.turn(-1);
				void focusRow();
				break;
			case "u":
				review.nextOpen();
				void focusRow();
				break;
			case "t":
				void decide("take");
				break;
			case "l":
				void decide("leave");
				break;
			case "n":
				goTo("#merge-note");
				break;
			case "Escape":
				// Leaving a field keeps what is written in it.
				void focusRow();
				break;
			default:
				return;
		}
		e.preventDefault();
	}
</script>

<svelte:window onkeydown={keydown} />

<input
	bind:this={fileInput}
	id="merge-file"
	type="file"
	accept=".zip,application/zip"
	class="hidden"
	aria-label="Project file to merge"
	onchange={(e) => takeFiles(e.currentTarget)}
>

{#snippet problem()}
	{#if merge.error}
		<Alert.Root variant="destructive" role="alert" data-testid="merge-error">
			<Alert.Description class="flex flex-wrap items-center gap-2">
				<span class="min-w-0 break-words">{merge.error}</span>
				{#if merge.unfinished && !review}
					<Button variant="outline" size="xs" onclick={() => merge.discard()}
						>Discard the file</Button
					>
				{/if}
			</Alert.Description>
		</Alert.Root>
	{/if}
{/snippet}

{#if review && overview && merge.stored}
	<div class="flex h-full flex-col">
		<div class="flex flex-wrap items-center gap-x-4 gap-y-2 border-b px-3 py-2">
			<div class="flex min-w-0 flex-col">
				<h2 class="font-semibold">
					{from === null
						? "Merge a file"
						: from === "you"
							? "Merge your file"
							: `Merge ${from}'s file`}
				</h2>
				<p class="truncate text-xs text-muted-foreground">
					{overview.exported === null
						? merge.stored.file
						: `${merge.stored.file}, saved ${moment(overview.exported)}`}
				</p>
			</div>
			<p class="text-sm" role="status" data-testid="merge-counts">
				{#if overview.all.open > 0}
					<span class="text-warning">{overview.all.open} to decide</span>
					·
				{/if}
				{comingIn}
				to take in · {overview.all.left_out} left out
			</p>
			<div class="ml-auto flex flex-wrap items-center gap-2">
				{#if overview.all.open > 0}
					<Button
						variant="outline"
						size="sm"
						title="The next change that has to be decided (u)"
						onclick={() => {
							review.nextOpen();
							void focusRow();
						}}
						>Next to decide</Button
					>
				{/if}
				<Button variant="ghost" size="sm" onclick={() => (discarding = true)}>Discard…</Button>
				<Button variant="outline" size="sm" onclick={onLater}>Finish later</Button>
				<Button
					size="sm"
					disabled={overview.all.open > 0}
					title={overview.all.open > 0
						? "Something still has to be decided"
						: "Puts what comes in into your project"}
					onclick={() => onReplaced(() => merge.finish())}
					>Merge</Button
				>
			</div>
			<div class="flex w-full flex-col gap-2 empty:hidden">
				{#if overview.unseen > 0}
					<p class="text-xs text-muted-foreground" data-testid="unseen">
						{from === null || from === "you" ? "The file does not have" : `${from} has not seen`}
						{count(overview.unseen, "change")}
						of yours.
					</p>
				{/if}
				{#if overview.ahead.length > 0}
					<p class="text-xs text-warning">
						The clock of {listed(overview.ahead.map(review.coders.name))} was far ahead when this
						was made. Times shown may be off, and what they did can win over later work.
					</p>
				{/if}
				{#if merge.save.error}
					<p class="text-xs text-destructive" role="alert">
						What you decide here could not be stored ({merge.save.error}). It is kept as long as
						this tab is open.
					</p>
				{/if}
				{@render problem()}
			</div>
		</div>
		<div class="flex min-h-0 flex-1">
			<Kinds {review} />
			<Resizable.PaneGroup
				direction="horizontal"
				class="min-h-0 flex-1"
				autoSaveId="annotation-station-merge"
			>
				<Resizable.Pane defaultSize={45} minSize={25}><List {review} /></Resizable.Pane>
				<Resizable.Handle withHandle title="Width of the changes and the details" />
				<Resizable.Pane defaultSize={55} minSize={25}>
					<div class="relative h-full overflow-y-auto">
						{#if review.detail}
							{#key JSON.stringify(review.detail.item.about)}
								<Details {ws} {review} detail={review.detail} />
							{/key}
						{/if}
					</div>
				</Resizable.Pane>
			</Resizable.PaneGroup>
		</div>
	</div>
{:else}
	<div class="mx-auto flex max-w-3xl flex-col gap-6 p-4">
		<div class="flex flex-col gap-3">
			<h2 class="font-semibold outline-none" tabindex="-1" bind:this={title}>Merge</h2>
			<p class="text-sm text-muted-foreground">
				Take what others did into your copy. You see everything that is new in their project file,
				and decide what comes in. Your project does not change before you confirm.
			</p>
			{@render problem()}
			{#if merge.nothingNew}
				{@const { file, from, unseen } = merge.nothingNew}
				<Alert.Root role="status" data-testid="nothing-new">
					<Alert.Title>Nothing new in {file}</Alert.Title>
					<Alert.Description>
						Your copy has everything that is in it.
						{#if unseen > 0}
							{from === null ? "The file does not have" : `${from} had not seen`}
							{count(unseen, "change")}
							of yours: send your project, so that they get them.
						{/if}
					</Alert.Description>
				</Alert.Root>
			{/if}
			<div class="flex flex-wrap items-center gap-3">
				<Button onclick={() => fileInput?.click()}>Choose a project file…</Button>
				<span class="text-sm text-muted-foreground">or drop one anywhere in this window</span>
			</div>
		</div>
		{#if merge.stored?.done}
			{@const { file, done } = merge.stored}
			{@const kept = merge.earlier.some((state) => state.at === done.kept)}
			<LastMerge
				{ws}
				{file}
				{done}
				{onGoThrough}
				{onRecheck}
				onUndo={kept ? () => (returning = done.kept) : null}
			/>
		{/if}
		<EarlierStates states={merge.earlier} onChosen={(at) => (returning = at)} />
		<GoBack bind:to={returning} onReturn={(at) => onReplaced(() => merge.returnTo(at))} />
	</div>
{/if}

<Dialog.Root bind:open={discarding}>
	<Dialog.Content
		onCloseAutoFocus={(e) => {
			// If the file is gone already, so is its button.
			if (review) return;
			e.preventDefault();
			title?.focus();
		}}
	>
		<Dialog.Header>
			<Dialog.Title>Discard this file?</Dialog.Title>
			<Dialog.Description>
				The app forgets it and what you decided about it. Your project stays as it is, and you can
				choose the file again later.
			</Dialog.Description>
		</Dialog.Header>
		<div class="flex gap-2">
			<Button
				variant="destructive"
				onclick={() => {
					discarding = false;
					void merge.discard().then(goOnFromTitle);
				}}
				>Discard</Button
			>
			<Button variant="ghost" onclick={() => (discarding = false)}>Cancel</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={merge.waiting !== null}
	onOpenChange={(open) => {
		if (!open) merge.waiting = null;
	}}
>
	<Dialog.Content>
		{#if merge.waiting && merge.stored}
			<Dialog.Header>
				<Dialog.Title>Merge {merge.waiting.name} instead?</Dialog.Title>
				<Dialog.Description>
					You have not finished merging {merge.stored.file}. The app keeps one file at a time: if
					you go on with the new one, it forgets the other and what you decided about it.
				</Dialog.Description>
			</Dialog.Header>
			<div class="flex gap-2">
				<Button onclick={() => merge.chooseWaiting()}>Merge the new one</Button>
				<Button variant="ghost" onclick={() => (merge.waiting = null)}>Keep the other</Button>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
