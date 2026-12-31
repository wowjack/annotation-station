<script lang="ts">
	// Going on at one level of the groups, or by unit (SPEC §4.8): the one before, the one
	// after, or any from a list that says how much of each is coded.
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import { Popover } from "bits-ui";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import type { Level, Step } from "$lib/core/types";
	import type { WorkspaceState } from "../state.svelte";
	import { shownValue } from "../walk.svelte";

	let { ws, level, i }: { ws: WorkspaceState; level: Level; i: number } = $props();

	/** More than this is for typing, not for scrolling. */
	const MAX_LISTED = 200;

	const field = $derived(ws.walk.groupFields[i]);
	const name = $derived(field ?? "unit");
	const within = $derived(field !== undefined && field in ws.walk.within);

	let open = $state(false);
	let query = $state("");
	let highlighted = $state(0);
	let list = $state<HTMLElement | null>(null);
	const id = $props.id();

	const steps = $derived(open ? ws.walk.beside(i) : []);
	const found = $derived(
		steps.filter((s) => shownValue(s.value).toLowerCase().includes(query.trim().toLowerCase())),
	);
	/** Of very many, the ones around where one is. */
	const from = $derived(
		query.trim() === "" && found.length > MAX_LISTED
			? Math.min(Math.max(0, level.at - MAX_LISTED / 2), found.length - MAX_LISTED)
			: 0,
	);
	const listed = $derived(found.slice(from, from + MAX_LISTED));

	$effect(() => {
		list?.children[highlighted]?.scrollIntoView({ block: "nearest" });
	});

	function opened(now: boolean) {
		open = now;
		query = "";
		highlighted = now ? level.at - from : 0;
	}

	function choose(step: Step | undefined) {
		if (!step) return;
		opened(false);
		ws.walk.go(i, step);
	}

	function keydown(e: KeyboardEvent) {
		if (e.key === "ArrowDown") highlighted = Math.min(listed.length - 1, highlighted + 1);
		else if (e.key === "ArrowUp") highlighted = Math.max(0, highlighted - 1);
		else if (e.key === "Enter") choose(listed[highlighted]);
		else return;
		e.preventDefault();
	}
</script>

<div
	class="flex items-center rounded-lg border bg-background {within ? 'border-primary' : ''}"
	role="group"
	aria-label={name}
	data-testid="stepper"
>
	<Button
		variant="ghost"
		size="icon"
		aria-label={`Previous ${name}`}
		title={level.prev && `Previous ${name}: ${shownValue(level.prev.value)}`}
		disabled={!level.prev}
		onclick={() => level.prev && ws.walk.go(i, level.prev)}
	>
		<ChevronLeft />
	</Button>
	<Popover.Root {open} onOpenChange={opened}>
		<Popover.Trigger
			class="flex max-w-44 min-w-16 flex-col rounded-md px-1.5 py-0.5 text-left hover:bg-accent"
		>
			<span class="sr-only">Choose {name}:</span>
			<span class="max-w-full truncate text-xs text-muted-foreground"
				>{level.field ?? "unit"}
				{level.at + 1}/{level.of}</span
			>
			<span class="max-w-full truncate font-medium" data-testid="here"
				>{shownValue(level.here.value)}</span
			>
		</Popover.Trigger>
		<Popover.Portal>
			<Popover.Content
				side="top"
				sideOffset={8}
				align="start"
				role="dialog"
				aria-label={`Choose ${name}`}
				class="z-50 flex max-h-(--bits-popover-content-available-height) w-72 max-w-[95vw] flex-col gap-2 rounded-lg bg-popover p-2 text-sm text-popover-foreground shadow-md ring-1 ring-foreground/10"
			>
				<Input
					role="combobox"
					aria-expanded="true"
					aria-controls={`${id}-list`}
					aria-activedescendant={listed.length > 0 ? `${id}-${highlighted}` : undefined}
					aria-autocomplete="list"
					aria-label={`Find ${name}`}
					placeholder="Type to find"
					class="h-8"
					bind:value={query}
					oninput={() => (highlighted = 0)}
					onkeydown={keydown}
				/>
				<ul
					bind:this={list}
					id={`${id}-list`}
					class="flex max-h-72 flex-col overflow-y-auto"
					role="listbox"
					aria-label={name}
					tabindex="-1"
				>
					{#each listed as step, at (step.unit)}
						{@const done = step.coded === step.units}
						<li
							id={`${id}-${at}`}
							role="option"
							aria-selected={at === highlighted}
							aria-current={step.unit === level.here.unit}
							class="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1 {at === highlighted ? 'bg-accent' : ''}"
							onmousemove={() => (highlighted = at)}
							onclick={() => choose(step)}
							onkeydown={() => {}}
						>
							<span
								class="flex-1 truncate {step.unit === level.here.unit ? 'font-semibold' : ''}"
								title={step.value}
								>{shownValue(step.value)}</span
							>
							<span class="text-xs text-muted-foreground"
								>{field === undefined
									? done
										? "coded ✓"
										: ""
									: `${step.coded}/${step.units} coded${done ? " ✓" : ""}`}</span
							>
						</li>
					{:else}
						<li class="px-2 py-1 text-muted-foreground" role="presentation">
							Nothing is called that.
						</li>
					{/each}
				</ul>
				{#if found.length > listed.length}
					<p class="px-2 text-xs text-muted-foreground">
						{listed.length}
						of {found.length}: type to find the others.
					</p>
				{/if}
			</Popover.Content>
		</Popover.Portal>
	</Popover.Root>
	{#if field !== undefined}
		<Button
			variant={within ? "default" : "ghost"}
			size="xs"
			aria-pressed={within}
			aria-label={`Only this ${name}`}
			title={within ? `Show every ${name} again` : `Show only this ${name}`}
			onclick={() => ws.walk.stayWithin(field, !within)}
			>Only</Button
		>
	{/if}
	<Button
		variant="ghost"
		size="icon"
		aria-label={`Next ${name}`}
		title={level.next && `Next ${name}: ${shownValue(level.next.value)}`}
		disabled={!level.next}
		onclick={() => level.next && ws.walk.go(i, level.next)}
	>
		<ChevronRight />
	</Button>
</div>
