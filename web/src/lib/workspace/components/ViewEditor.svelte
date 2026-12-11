<script lang="ts">
	// The view editor (SPEC §6.5): a side sheet with a live preview of the first page.
	// Saving changes the view for everyone; "Save as new" makes a copy.
	import { untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import * as Sheet from "$lib/components/ui/sheet";
	import type { Filter } from "$lib/core/types/Filter";
	import type { ViewDef } from "$lib/core/types/ViewDef";
	import { shownValue, type WorkspaceState } from "../state.svelte";
	import ViewSettings from "./ViewSettings.svelte";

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

			<ViewSettings bind:view={draft} {fields} />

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
