<script lang="ts">
	// What each column of the data is for (SPEC §6.1): which ones group and order the units,
	// which are shown and how, and which one holds codes. Used by the new-project wizard and
	// by Project info.
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { BookRef } from "$lib/core/types/BookRef";
	import type { Setup } from "$lib/core/types/Setup";
	import { rendererFor, renderers, resolveOptions } from "$lib/renderers/registry";

	let {
		setup = $bindable(),
		fields,
		codebooks = [],
	}: {
		setup: Setup;
		fields: string[];
		/** The project's codebooks, the original one first; a choice only if there are several. */
		codebooks?: BookRef[];
	} = $props();

	const selectClass = "h-8 rounded-lg border border-input bg-transparent px-2 text-sm";

	function reshuffle() {
		setup.order = { kind: "shuffled", seed: crypto.getRandomValues(new Uint32Array(1))[0] ?? 1 };
	}

	const MAX_GROUPS = 5;
	const groups = $derived(setup.group_by);

	/**
	 * Sets the field grouped by at one level; without one, that level goes away. A field
	 * already used at another level changes places with this one.
	 */
	function setGroup(level: number, field: string) {
		const old = groups[level];
		const next = groups.map((f) => (f === field && old !== undefined ? old : f));
		next.splice(level, 1, ...(field ? [field] : []));
		setup.group_by = next;
	}

	function setOrder(kind: string) {
		if (kind === "source") setup.order = { kind: "source" };
		else if (kind === "sorted")
			setup.order = { kind: "sorted", keys: [{ field: fields[0] ?? "", descending: false }] };
		else reshuffle();
	}

	/** Which field holds codes, or none with "". */
	function setCodes(field: string) {
		const { separator = ",", label = "Suggested", names = {}, codebook } = setup.codes ?? {};
		setup.codes = field ? { field, separator, label, names, codebook } : null;
	}

	function moveField(i: number, by: number) {
		const list = setup.show;
		const [item] = list.splice(i, 1);
		if (item) list.splice(Math.max(0, Math.min(list.length, i + by)), 0, item);
	}
</script>

<div class="flex flex-wrap gap-4">
	<div class="flex flex-col gap-1.5">
		<Label for="setup-group">Group by</Label>
		<!-- One more than there are, to add the next. -->
		{#each [...groups, ""].slice(0, MAX_GROUPS) as group, i (i)}
			<select
				id={i === 0 ? "setup-group" : undefined}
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
		<Label for="setup-order">Order</Label>
		<select
			id="setup-order"
			class={selectClass}
			value={setup.order.kind}
			onchange={(e) => setOrder(e.currentTarget.value)}
		>
			<option value="source">As imported</option>
			<option value="sorted">Sorted</option>
			<option value="shuffled">Shuffled</option>
		</select>
	</div>
	<div class="flex flex-col gap-1.5">
		<Label for="setup-layout">Layout</Label>
		<select id="setup-layout" class={selectClass} bind:value={setup.layout}>
			<option value="focus">Focus (one at a time)</option>
			<option value="list">List</option>
			<option value="table">Table</option>
		</select>
	</div>
	<div class="flex flex-col gap-1.5">
		<Label for="setup-page-size">Page size</Label>
		<Input
			id="setup-page-size"
			type="number"
			min={10}
			max={500}
			class="h-8 w-24"
			bind:value={setup.page_size}
		/>
	</div>
</div>

{#if setup.order.kind === "sorted"}
	{@const keys = setup.order.keys}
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
{:else if setup.order.kind === "shuffled"}
	<div class="flex items-center gap-2">
		<span>Seed {setup.order.seed}</span>
		<Button variant="outline" size="xs" onclick={reshuffle}>Reshuffle</Button>
	</div>
{/if}

<fieldset class="flex flex-col gap-2">
	<legend class="font-medium">Fields shown</legend>
	{#each setup.show as shown, i (i)}
		{@const r = rendererFor(shown.renderer)}
		<div class="flex flex-col gap-2 rounded-lg border p-2" data-testid="shown-field">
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
				<label class="flex items-center gap-1"
					><input type="checkbox" bind:checked={shown.table}>
					in tables</label
				>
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
					disabled={i === setup.show.length - 1}
					aria-label="Move down"
					>↓</Button
				>
				<Button
					variant="ghost"
					size="xs"
					onclick={() => setup.show.splice(i, 1)}
					disabled={setup.show.length === 1}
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
		onclick={() => setup.show.push({ field: fields[0] ?? "", renderer: "text", options: {}, table: true })}
		>Add a field</Button
	>
</fieldset>

<div class="flex flex-wrap gap-4">
	<div class="flex flex-col gap-1.5">
		<Label for="setup-codes">Codes in the data</Label>
		<select
			id="setup-codes"
			class={selectClass}
			value={setup.codes?.field ?? ""}
			onchange={(e) => setCodes(e.currentTarget.value)}
		>
			<option value="">No field holds codes</option>
			{#each fields as f (f)}
				<option value={f}>{f}</option>
			{/each}
		</select>
	</div>
	{#if setup.codes}
		<div class="flex flex-col gap-1.5">
			<Label for="setup-separator">Between two codes</Label>
			<Input
				id="setup-separator"
				class="h-8 w-24"
				maxlength={10}
				bind:value={setup.codes.separator}
			/>
		</div>
		<div class="flex flex-col gap-1.5">
			<Label for="setup-label">Shown as the codes of</Label>
			<Input id="setup-label" class="h-8 w-40" maxlength={80} bind:value={setup.codes.label} />
		</div>
		{#if codebooks.length > 1}
			{@const original = codebooks[0]?.id}
			<div class="flex flex-col gap-1.5">
				<Label for="setup-codebook">Names of codes in</Label>
				<select
					id="setup-codebook"
					class={selectClass}
					value={setup.codes.codebook ?? original}
					onchange={(e) => {
						const id = e.currentTarget.value;
						if (setup.codes) setup.codes.codebook = id === original ? undefined : id;
					}}
				>
					{#each codebooks as book (book.id)}
						<option value={book.id}>{book.name}</option>
					{/each}
				</select>
			</div>
		{/if}
	{/if}
</div>
{#if setup.codes}
	<p class="text-xs text-muted-foreground">
		The field lists codes by name. They become the codes of one more coder with this name.
	</p>
{/if}
