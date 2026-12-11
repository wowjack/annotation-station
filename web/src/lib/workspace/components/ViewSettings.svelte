<script lang="ts">
	// How a view walks through the units and what it shows of each: grouping, order, layout
	// and fields (SPEC §6.1). Used by the view editor and the new-project wizard; filters
	// are the editor's, since a new project has no codes or coders to filter by.
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { ViewDef } from "$lib/core/types/ViewDef";
	import { rendererFor, renderers, resolveOptions } from "$lib/renderers/registry";
	import { groupFields } from "../state.svelte";

	let { view = $bindable(), fields }: { view: ViewDef; fields: string[] } = $props();

	const selectClass = "h-8 rounded-lg border border-input bg-transparent px-2 text-sm";

	function reshuffle() {
		view.order = { kind: "shuffled", seed: crypto.getRandomValues(new Uint32Array(1))[0] ?? 1 };
	}

	const MAX_GROUPS = 5;
	const groups = $derived(groupFields(view.group_by));

	/**
	 * Sets the field grouped by at one level; without one, that level goes away. A field
	 * already used at another level changes places with this one.
	 */
	function setGroup(level: number, field: string) {
		const old = groups[level];
		const next = groups.map((f) => (f === field && old !== undefined ? old : f));
		next.splice(level, 1, ...(field ? [field] : []));
		view.group_by = next.length > 1 ? next : (next[0] ?? null);
	}

	function setOrder(kind: string) {
		if (kind === "source") view.order = { kind: "source" };
		else if (kind === "sorted")
			view.order = { kind: "sorted", keys: [{ field: fields[0] ?? "", descending: false }] };
		else reshuffle();
	}

	function moveField(i: number, by: number) {
		const list = view.fields;
		const [item] = list.splice(i, 1);
		if (item) list.splice(Math.max(0, Math.min(list.length, i + by)), 0, item);
	}
</script>

<div class="flex flex-wrap gap-4">
	<div class="flex flex-col gap-1.5">
		<Label for="view-group">Group by</Label>
		<!-- One more than there are, to add the next. -->
		{#each [...groups, ""].slice(0, MAX_GROUPS) as group, i (i)}
			<select
				id={i === 0 ? "view-group" : undefined}
				aria-label={i === 0 ? undefined : `Then group by ${i + 1}`}
				class={selectClass}
				value={group}
				onchange={(e) => setGroup(i, e.currentTarget.value)}
			>
				<option value="">{i === 0 ? "No grouping" : "then by…"}</option>
				{#each fields.filter((f) => group !== "" || !groups.includes(f)) as f (f)}
					<option value={f}>{f}</option>
				{/each}
			</select>
		{/each}
	</div>
	<div class="flex flex-col gap-1.5">
		<Label for="view-order">Order</Label>
		<select
			id="view-order"
			class={selectClass}
			value={view.order.kind}
			onchange={(e) => setOrder(e.currentTarget.value)}
		>
			<option value="source">As imported</option>
			<option value="sorted">Sorted</option>
			<option value="shuffled">Shuffled</option>
		</select>
	</div>
	<div class="flex flex-col gap-1.5">
		<Label for="view-layout">Layout</Label>
		<select id="view-layout" class={selectClass} bind:value={view.layout}>
			<option value="focus">Focus (one at a time)</option>
			<option value="list">List</option>
			<option value="table">Table</option>
		</select>
	</div>
	<div class="flex flex-col gap-1.5">
		<Label for="view-page-size">Page size</Label>
		<Input
			id="view-page-size"
			type="number"
			min={10}
			max={500}
			class="h-8 w-24"
			bind:value={view.page_size}
		/>
	</div>
</div>

{#if view.order.kind === "sorted"}
	{@const keys = view.order.keys}
	<fieldset class="flex flex-col gap-2">
		<legend class="font-medium">Sort by</legend>
		{#each keys as key, i (i)}
			<div class="flex items-center gap-2">
				<select class={selectClass} aria-label={`Sort field ${i + 1}`} bind:value={key.field}>
					{#each fields as f (f)}
						<option value={f}>{f}</option>
					{/each}
				</select>
				<label class="flex items-center gap-1"
					><input type="checkbox" bind:checked={key.descending}>
					descending</label
				>
				<Button
					variant="ghost"
					size="xs"
					onclick={() => keys.splice(i, 1)}
					disabled={keys.length === 1}
					>Remove</Button
				>
			</div>
		{/each}
		{#if keys.length < 5}
			<Button
				variant="outline"
				size="xs"
				class="w-fit"
				onclick={() => keys.push({ field: fields[0] ?? "", descending: false })}
				>Add a sort field</Button
			>
		{/if}
	</fieldset>
{:else if view.order.kind === "shuffled"}
	<div class="flex items-center gap-2">
		<span>Seed {view.order.seed}</span>
		<Button variant="outline" size="xs" onclick={reshuffle}>Reshuffle</Button>
	</div>
{/if}

<fieldset class="flex flex-col gap-2">
	<legend class="font-medium">Fields shown</legend>
	{#each view.fields as shown, i (i)}
		{@const r = rendererFor(shown.renderer)}
		<div class="flex flex-col gap-2 rounded-lg border p-2" data-testid="view-field">
			<div class="flex flex-wrap items-center gap-2">
				<select class={selectClass} aria-label={`Field ${i + 1}`} bind:value={shown.field}>
					{#each fields as f (f)}
						<option value={f}>{f}</option>
					{/each}
				</select>
				<select
					class={selectClass}
					aria-label={`Renderer ${i + 1}`}
					value={shown.renderer}
					onchange={(e) => {
						// A new renderer starts from its own defaults, not the old one's options.
						shown.renderer = e.currentTarget.value;
						shown.options = resolveOptions(rendererFor(shown.renderer).def.options, {});
					}}
				>
					{#if !r.known}
						<option value={shown.renderer}>{shown.renderer} (unknown: shown as text)</option>
					{/if}
					{#each renderers as def (def.id)}
						<option value={def.id}>{def.label}</option>
					{/each}
				</select>
				<Button
					variant="ghost"
					size="xs"
					onclick={() => moveField(i, -1)}
					disabled={i === 0}
					aria-label="Move up"
					>↑</Button
				>
				<Button
					variant="ghost"
					size="xs"
					onclick={() => moveField(i, 1)}
					disabled={i === view.fields.length - 1}
					aria-label="Move down"
					>↓</Button
				>
				<Button
					variant="ghost"
					size="xs"
					onclick={() => view.fields.splice(i, 1)}
					disabled={view.fields.length === 1}
					>Remove</Button
				>
			</div>
			{#if r.known && r.def.options.length > 0}
				<OptionsForm specs={r.def.options} bind:value={shown.options} idPrefix={`field-${i}`} />
			{/if}
		</div>
	{/each}
	<Button
		variant="outline"
		size="xs"
		class="w-fit"
		onclick={() => view.fields.push({ field: fields[0] ?? "", renderer: "text", options: {} })}
		>Add a field</Button
	>
</fieldset>
