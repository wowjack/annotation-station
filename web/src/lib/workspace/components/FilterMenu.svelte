<script lang="ts">
	// The filter menu (SPEC §4.9): which units to look at, by codes, flags and column values.
	// Every change applies at once; nothing of it is shared or saved.
	import { Popover } from "bits-ui";
	import { Button } from "$lib/components/ui/button";
	import type { Filter } from "$lib/core/types/Filter";
	import type { WorkspaceState } from "../state.svelte";
	import { shownValue } from "../walk.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	/** A column with more different values than this is for searching, not for choosing. */
	const MAX_VALUES = 100;

	const count = $derived(ws.walk.filters.length);
	const nodes = $derived(ws.codebook.tree);
	const coders = $derived([
		{ value: "me", label: "me" },
		...ws.coders
			.filter((c) => c.id !== ws.app.coderId)
			.map((c) => ({ value: c.id, label: c.name })),
		{ value: "anyone", label: "anyone" },
	]);
	const codings = $derived([...coders, { value: "consensus", label: "the consensus" }]);

	const add = (filter: Filter) => ws.walk.setFilters([...ws.walk.filters, filter]);
	const replace = (i: number, filter: Filter) =>
		ws.walk.setFilters(ws.walk.filters.map((f, at) => (at === i ? filter : f)));

	type Coding = Extract<Filter, { kind: "coded" | "nothing_applies" | "has_code" }>;
	type Condition = "uncoded" | "coded" | "nothing" | "has" | "lacks";
	function condition(f: Coding): Condition {
		if (f.kind === "nothing_applies") return "nothing";
		if (f.kind === "coded") return f.coded ? "coded" : "uncoded";
		return f.has ? "has" : "lacks";
	}
	/** Between a condition and whose coding it is about. */
	const JOINED: Record<Coding["kind"], string> = {
		coded: "by",
		nothing_applies: "says",
		has_code: "from",
	};

	function setCondition(i: number, filter: Coding, next: Condition) {
		const by = filter.by;
		const code =
			filter.kind === "has_code" ? filter.code : nodes.find((n) => n.kind === "code")?.id;
		if (next === "nothing") replace(i, { kind: "nothing_applies", by });
		else if (next === "coded" || next === "uncoded")
			replace(i, { kind: "coded", by, coded: next === "coded" });
		else if (code) replace(i, { kind: "has_code", by, code, has: next === "has" });
	}

	/** The column last asked for that has too many values to choose from. */
	let tooMany = $state<string | null>(null);

	/** The filter for a column's first value, unless it is not for choosing. */
	function onColumn(field: string, i: number): Filter | null {
		const values = ws.walk.filterValues(field, i);
		const first = values[0];
		return first && values.length <= MAX_VALUES
			? { kind: "field_is", field, values: [first.value] }
			: null;
	}

	/** Starts with the first column one can choose in, after the ones with a picker. */
	function addColumn() {
		const fields = new Set([...ws.setup.show.map((f) => f.field), ...ws.info.fields]);
		const order = [...fields].sort(
			(a, b) => Number(ws.walk.groupFields.includes(a)) - Number(ws.walk.groupFields.includes(b)),
		);
		for (const field of order) {
			const filter = onColumn(field, -1);
			if (filter) {
				tooMany = null;
				return add(filter);
			}
		}
		tooMany = "Every column";
	}

	function setColumn(i: number, select: HTMLSelectElement, current: string) {
		const filter = onColumn(select.value, i);
		tooMany = filter ? null : select.value;
		if (filter) replace(i, filter);
		else select.value = current;
	}
</script>

<Popover.Root>
	<Popover.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant={count > 0 ? "secondary" : "outline"} size="sm"
				>Filter{count > 0 ? ` (${count})` : ""}</Button
			>
		{/snippet}
	</Popover.Trigger>
	<Popover.Portal>
		<Popover.Content
			side="top"
			sideOffset={8}
			align="end"
			role="dialog"
			aria-label="Filter"
			class="z-50 flex max-h-(--bits-popover-content-available-height) w-[34rem] max-w-[95vw] flex-col gap-3 overflow-y-auto rounded-lg bg-popover p-3 text-sm text-popover-foreground shadow-md ring-1 ring-foreground/10"
		>
			<div class="flex items-center gap-2">
				<span role="status" data-testid="filter-count"
					>{ws.walk.result.page?.total ?? 0}
					of {ws.info.units} units shown</span
				>
				{#if count > 0}
					<Button class="ml-auto" variant="ghost" size="xs" onclick={() => ws.walk.setFilters([])}
						>Clear all</Button
					>
				{/if}
			</div>
			{#if ws.walk.result.error}
				<p class="text-destructive" role="alert">{ws.walk.result.error}</p>
			{/if}

			{#each ws.walk.filters as filter, i (i)}
				<div class="flex flex-wrap items-center gap-1.5 rounded-lg border p-2" data-testid="filter">
					{#if filter.kind === "coded" || filter.kind === "nothing_applies" || filter.kind === "has_code"}
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="Codes"
							value={condition(filter)}
							onchange={(e) => setCondition(i, filter, e.currentTarget.value as Condition)}
						>
							<option value="uncoded">not coded</option>
							<option value="coded">coded</option>
							<option value="nothing">nothing applies</option>
							<option value="has" disabled={nodes.length === 0}>has the code</option>
							<option value="lacks" disabled={nodes.length === 0}>does not have the code</option>
						</select>
						{#if filter.kind === "has_code"}
							<select
								class="native-select h-7 max-w-52 px-1.5"
								aria-label="Code"
								value={filter.code}
								onchange={(e) => replace(i, { ...filter, code: e.currentTarget.value })}
							>
								{#if !ws.nodes.has(filter.code)}
									<option value={filter.code}>(no longer in the codebook)</option>
								{/if}
								{#each nodes as n (n.id)}
									<option value={n.id}>
										{"  ".repeat(n.depth)}
										{n.kind === "group"
											? `${n.name} (any of its codes)`
											: n.name}
									</option>
								{/each}
							</select>
						{/if}
						<span>{JOINED[filter.kind]}</span>
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="From"
							value={filter.by}
							onchange={(e) => replace(i, { ...filter, by: e.currentTarget.value })}
						>
							{#each codings as o (o.value)}
								<option value={o.value}>{o.label}</option>
							{/each}
						</select>
					{:else if filter.kind === "field_is"}
						{@const values = ws.walk.filterValues(filter.field, i)}
						{@const chosen = filter.values[0]}
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="Column"
							value={filter.field}
							onchange={(e) => setColumn(i, e.currentTarget, filter.field)}
						>
							{#each ws.info.fields as f (f)}
								<option value={f}>{f}</option>
							{/each}
						</select>
						<span>is</span>
						<!-- By index: an empty value is a value too. -->
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="Value"
							value={String(values.findIndex((v) => v.value === chosen))}
							onchange={(e) => {
									const value = values[Number(e.currentTarget.value)]?.value;
									if (value !== undefined) replace(i, { ...filter, values: [value] });
								}}
						>
							{#if !values.some((v) => v.value === chosen)}
								<option value="-1">{shownValue(chosen ?? "")} – 0</option>
							{/if}
							{#each values as v, at (v.value)}
								<option value={String(at)}>{shownValue(v.value)} – {v.units}</option>
							{/each}
						</select>
					{:else if filter.kind === "discuss"}
						<span>flagged by</span>
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="Flagged by"
							value={filter.by}
							onchange={(e) => replace(i, { ...filter, by: e.currentTarget.value })}
						>
							{#each coders as o (o.value)}
								<option value={o.value}>{o.label}</option>
							{/each}
						</select>
					{:else if filter.kind === "other_codebook"}
						<span>coded with another codebook by</span>
						<select
							class="native-select h-7 max-w-52 px-1.5"
							aria-label="Coded with another codebook by"
							value={filter.by}
							onchange={(e) => replace(i, { ...filter, by: e.currentTarget.value })}
						>
							{#each coders as o (o.value)}
								<option value={o.value}>{o.label}</option>
							{/each}
						</select>
					{:else if filter.kind === "to_recheck"}
						<span>to re-check</span>
					{:else}
						<span>coders disagree</span>
					{/if}
					<Button
						class="ml-auto"
						variant="ghost"
						size="xs"
						aria-label={`Remove filter ${i + 1}`}
						onclick={() => ws.walk.setFilters(ws.walk.filters.filter((_, at) => at !== i))}
						>Remove</Button
					>
				</div>
			{/each}

			{#if tooMany !== null}
				<p class="text-xs text-muted-foreground" role="status" data-testid="too-many">
					{tooMany}
					has more than {MAX_VALUES} different values: use the search for those.
				</p>
			{/if}
			<div
				class="flex flex-wrap items-center gap-1.5"
				role="group"
				aria-label={count > 0 ? "And also" : "Show only units with"}
			>
				<span class="w-full text-xs text-muted-foreground"
					>{count > 0 ? "And also:" : "Show only units with:"}</span
				>
				<Button
					variant="outline"
					size="xs"
					onclick={() => add({ kind: "coded", by: "me", coded: false })}
					>Not coded</Button
				>
				<Button
					variant="outline"
					size="xs"
					onclick={() => add({ kind: "nothing_applies", by: "me" })}
					>Nothing applies</Button
				>
				<Button
					variant="outline"
					size="xs"
					disabled={!nodes.some((n) => n.kind === "code")}
					onclick={() => {
						const code = nodes.find((n) => n.kind === "code")?.id;
						if (code) add({ kind: "has_code", code, by: "anyone", has: true });
					}}
					>A specific code</Button
				>
				<Button variant="outline" size="xs" onclick={addColumn}>A column value</Button>
				<Button variant="outline" size="xs" onclick={() => add({ kind: "discuss", by: "anyone" })}
					>Flagged</Button
				>
				{#if ws.coders.length > 1}
					<Button variant="outline" size="xs" onclick={() => add({ kind: "disagreement" })}
						>Disagreement</Button
					>
				{/if}
				<Button
					variant="outline"
					size="xs"
					onclick={() => add({ kind: "coded", by: "consensus", coded: false })}
					>No consensus</Button
				>
				{#if ws.books.length > 1}
					<Button
						variant="outline"
						size="xs"
						onclick={() => add({ kind: "other_codebook", by: "me" })}
						>Another codebook</Button
					>
				{/if}
				<Button variant="outline" size="xs" onclick={() => add({ kind: "to_recheck" })}
					>To re-check</Button
				>
			</div>
			{#if ws.info.independent}
				<p class="text-xs text-muted-foreground" data-testid="independently">
					Units are coded independently: what others said about a unit is only looked for in units
					that you have coded.
				</p>
			{/if}
		</Popover.Content>
	</Popover.Portal>
</Popover.Root>
