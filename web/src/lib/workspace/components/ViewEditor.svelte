<script lang="ts">
	// The view editor (SPEC §6.5): a side sheet with a live preview of the first page.
	// Saving changes the view for everyone; "Save as new" makes a copy.
	import { untrack } from "svelte";
	import OptionsForm from "$lib/components/OptionsForm.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import * as Sheet from "$lib/components/ui/sheet";
	import type { Filter } from "$lib/core/types/Filter";
	import type { ViewDef } from "$lib/core/types/ViewDef";
	import { rendererFor, renderers, resolveOptions } from "$lib/renderers/registry";
	import { groupFields, shownValue, type WorkspaceState } from "../state.svelte";

	type Mode = { kind: "edit"; id: string | null } | { kind: "new" };
	let { ws, mode, onClose }: { ws: WorkspaceState; mode: Mode; onClose: () => void } = $props();

	const fields = $derived(ws.app.query({ query: "project" }).fields);
	// The draft starts from the view as it is when the editor opens.
	let draft = $state<ViewDef>(
		untrack(() => {
			const start = structuredClone($state.snapshot(ws.view)) as ViewDef;
			if (mode.kind === "new") start.name = `${start.name} (copy)`;
			return start;
		}),
	);
	let confirmDelete = $state(false);

	const preview = $derived.by(() => {
		try {
			return {
				page: ws.app.query({ query: "page", view: $state.snapshot(draft) as ViewDef, page: 0 }),
				error: null,
			};
		} catch (e) {
			return { page: null, error: e instanceof Error ? e.message : String(e) };
		}
	});
	const codes = $derived(ws.codebook.tree.filter((n) => n.kind === "code"));
	const selectClass = "h-8 rounded-lg border border-input bg-transparent px-2 text-sm";

	const templates: Record<Filter["kind"], () => Filter> = {
		field_is: () => ({ kind: "field_is", field: fields[0] ?? "", values: [] }),
		text: () => ({ kind: "text", query: "" }),
		coded: () => ({ kind: "coded", by: "me", coded: false }),
		has_code: () => ({ kind: "has_code", code: codes[0]?.id ?? "c_0000000000", by: "me" }),
		discuss: () => ({ kind: "discuss", by: "anyone" }),
		disagreement: () => ({ kind: "disagreement" }),
		no_consensus: () => ({ kind: "no_consensus" }),
	};
	const filterLabel: Record<Filter["kind"], string> = {
		field_is: "Field is one of",
		text: "Contains text",
		coded: "Coded / not coded by",
		has_code: "Has code",
		discuss: "Flagged for discussion by",
		disagreement: "Coders disagree",
		no_consensus: "No consensus",
	};

	function marker(f: Filter): string | null {
		const known = (c: string) =>
			c === "me" || c === "anyone" || c === "consensus" || ws.coders.some((x) => x.id === c);
		if (f.kind === "has_code" && !ws.nodes.has(f.code))
			return "names a deleted or unknown code: matches nothing";
		if ("by" in f && !known(f.by)) return "names an unknown coder: matches nothing";
		return null;
	}

	function reshuffle() {
		draft.order = { kind: "shuffled", seed: crypto.getRandomValues(new Uint32Array(1))[0] ?? 1 };
	}

	const MAX_GROUPS = 5;
	const groups = $derived(groupFields(draft.group_by));

	/**
	 * Sets the field grouped by at one level; without one, that level goes away. A field
	 * already used at another level changes places with this one.
	 */
	function setGroup(level: number, field: string) {
		const old = groups[level];
		const next = groups.map((f) => (f === field && old !== undefined ? old : f));
		next.splice(level, 1, ...(field ? [field] : []));
		draft.group_by = next.length > 1 ? next : (next[0] ?? null);
	}

	function setOrder(kind: string) {
		if (kind === "source") draft.order = { kind: "source" };
		else if (kind === "sorted")
			draft.order = { kind: "sorted", keys: [{ field: fields[0] ?? "", descending: false }] };
		else reshuffle();
	}

	function moveField(i: number, by: number) {
		const list = draft.fields;
		const [item] = list.splice(i, 1);
		if (item) list.splice(Math.max(0, Math.min(list.length, i + by)), 0, item);
	}

	function save(asNew: boolean) {
		const def = $state.snapshot(draft) as ViewDef;
		const id = mode.kind === "edit" && !asNew ? mode.id : null;
		ws.run(() => {
			const done = ws.app.execute({ command: "put_view", id: id ?? undefined, def });
			ws.selectView(done.created[0] ?? id);
			onClose();
		});
	}

	function remove() {
		if (mode.kind !== "edit" || mode.id === null) return;
		const id = mode.id;
		ws.run(() => {
			ws.app.execute({ command: "delete_view", id });
			ws.selectView(null);
			onClose();
		});
	}

	const coderOptions = $derived([
		{ value: "me", label: "Me" },
		...ws.coders.map((c) => ({ value: c.id, label: c.name })),
	]);
</script>

<Sheet.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Sheet.Content side="right" class="w-full overflow-y-auto sm:max-w-xl">
		<Sheet.Header>
			<Sheet.Title>{mode.kind === "new" ? "New view" : "Edit view"}</Sheet.Title>
			<Sheet.Description
				>Views are shared: saving changes this view for everyone.</Sheet.Description
			>
		</Sheet.Header>
		<div class="flex flex-col gap-5 px-4 pb-4 text-sm">
			<div class="flex flex-col gap-1.5">
				<Label for="view-name">Name</Label>
				<Input id="view-name" bind:value={draft.name} maxlength={80} />
			</div>

			<fieldset class="flex flex-col gap-2">
				<legend class="font-medium">Filters (a unit must match all)</legend>
				{#each draft.filters as filter, i (i)}
					{@const warning = marker(filter)}
					<div class="flex flex-col gap-1 rounded-lg border p-2" data-testid="filter">
						<div class="flex flex-wrap items-center gap-2">
							<span class="font-medium">{filterLabel[filter.kind]}</span>
							{#if filter.kind === "field_is"}
								<select class={selectClass} aria-label="Field" bind:value={filter.field}>
									{#each fields as f (f)}
										<option value={f}>{f}</option>
									{/each}
								</select>
							{:else if filter.kind === "text"}
								<Input class="h-8 w-48" aria-label="Text" bind:value={filter.query} />
							{:else if filter.kind === "coded"}
								<select class={selectClass} aria-label="Coder" bind:value={filter.by}>
									{#each coderOptions as o (o.value)}
										<option value={o.value}>{o.label}</option>
									{/each}
								</select>
								<select
									class={selectClass}
									aria-label="Coded or not"
									value={filter.coded ? "yes" : "no"}
									onchange={(e) => (filter.coded = e.currentTarget.value === "yes")}
								>
									<option value="no">not coded</option>
									<option value="yes">coded</option>
								</select>
							{:else if filter.kind === "has_code"}
								<select class={selectClass} aria-label="Code" bind:value={filter.code}>
									{#if !ws.nodes.has(filter.code)}
										<option value={filter.code}>{filter.code} (unknown)</option>
									{/if}
									{#each codes as c (c.id)}
										<option value={c.id}>{c.name}</option>
									{/each}
								</select>
								<select class={selectClass} aria-label="By" bind:value={filter.by}>
									{#each coderOptions as o (o.value)}
										<option value={o.value}>{o.label}</option>
									{/each}
									<option value="anyone">Anyone</option>
									<option value="consensus">Consensus</option>
								</select>
							{:else if filter.kind === "discuss"}
								<select class={selectClass} aria-label="By" bind:value={filter.by}>
									<option value="anyone">Anyone</option>
									{#each coderOptions as o (o.value)}
										<option value={o.value}>{o.label}</option>
									{/each}
								</select>
							{/if}
							<Button
								variant="ghost"
								size="xs"
								class="ml-auto"
								onclick={() => draft.filters.splice(i, 1)}
								>Remove</Button
							>
						</div>
						{#if filter.kind === "field_is"}
							<textarea
								class="rounded-lg border p-2"
								rows="2"
								aria-label="Values, one per line"
								placeholder="One value per line"
								value={filter.values.join("\n")}
								oninput={(e) => (filter.values = e.currentTarget.value.split("\n").filter((v) => v !== ""))}
							></textarea>
						{/if}
						{#if warning}
							<p class="text-xs text-amber-700 dark:text-amber-400" data-testid="filter-warning">
								This filter {warning}.
							</p>
						{/if}
					</div>
				{/each}
				<select
					class={selectClass}
					aria-label="Add a filter"
					value=""
					onchange={(e) => {
						const kind = e.currentTarget.value as Filter["kind"];
						if (kind) draft.filters.push(templates[kind]());
						e.currentTarget.value = "";
					}}
				>
					<option value="">Add a filter…</option>
					{#each Object.entries(filterLabel) as [ kind, label ] (kind)}
						<option value={kind}>{label}</option>
					{/each}
				</select>
			</fieldset>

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
						value={draft.order.kind}
						onchange={(e) => setOrder(e.currentTarget.value)}
					>
						<option value="source">As imported</option>
						<option value="sorted">Sorted</option>
						<option value="shuffled">Shuffled</option>
					</select>
				</div>
				<div class="flex flex-col gap-1.5">
					<Label for="view-layout">Layout</Label>
					<select id="view-layout" class={selectClass} bind:value={draft.layout}>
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
						bind:value={draft.page_size}
					/>
				</div>
			</div>

			{#if draft.order.kind === "sorted"}
				{@const keys = draft.order.keys}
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
			{:else if draft.order.kind === "shuffled"}
				<div class="flex items-center gap-2">
					<span>Seed {draft.order.seed}</span>
					<Button variant="outline" size="xs" onclick={reshuffle}>Reshuffle</Button>
				</div>
			{/if}

			<fieldset class="flex flex-col gap-2">
				<legend class="font-medium">Fields shown</legend>
				{#each draft.fields as shown, i (i)}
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
								disabled={i === draft.fields.length - 1}
								aria-label="Move down"
								>↓</Button
							>
							<Button
								variant="ghost"
								size="xs"
								onclick={() => draft.fields.splice(i, 1)}
								disabled={draft.fields.length === 1}
								>Remove</Button
							>
						</div>
						{#if r.known && r.def.options.length > 0}
							<OptionsForm
								specs={r.def.options}
								bind:value={shown.options}
								idPrefix={`field-${i}`}
							/>
						{/if}
					</div>
				{/each}
				<Button
					variant="outline"
					size="xs"
					class="w-fit"
					onclick={() => draft.fields.push({ field: fields[0] ?? "", renderer: "text", options: {} })}
					>Add a field</Button
				>
			</fieldset>

			<section
				class="flex flex-col gap-1 rounded-lg bg-muted/50 p-2"
				aria-label="Preview"
				data-testid="view-preview"
			>
				<span class="font-medium">Preview</span>
				{#if preview.error}
					<p class="text-destructive">{preview.error}</p>
				{:else if preview.page}
					<p>{preview.page.total} units</p>
					<ol class="list-inside list-decimal text-xs">
						{#each preview.page.units.slice(0, 5) as unit (unit.id)}
							<li class="truncate">
								{#if unit.group.length > 0}
									<span class="text-muted-foreground"
										>[{unit.group.map(shownValue).join(" · ")}]</span
									>
								{/if}
								{unit.fields[draft.fields[0]?.field ?? ""] ?? unit.id}
							</li>
						{/each}
					</ol>
				{/if}
			</section>

			<div class="flex flex-wrap gap-2">
				{#if mode.kind === "edit" && mode.id !== null}
					<Button onclick={() => save(false)} disabled={preview.error !== null}>Save</Button>
				{/if}
				<Button
					variant={mode.kind === "edit" && mode.id !== null ? "outline" : "default"}
					onclick={() => save(true)}
					disabled={preview.error !== null}
					>Save as new</Button
				>
				<Button variant="ghost" onclick={onClose}>Cancel</Button>
				{#if mode.kind === "edit" && mode.id !== null}
					{#if confirmDelete}
						<Button variant="destructive" class="ml-auto" onclick={remove}
							>Really delete this view for everyone</Button
						>
					{:else}
						<Button variant="ghost" class="ml-auto" onclick={() => (confirmDelete = true)}
							>Delete view</Button
						>
					{/if}
				{/if}
			</div>
		</div>
	</Sheet.Content>
</Sheet.Root>
