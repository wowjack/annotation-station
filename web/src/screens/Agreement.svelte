<script lang="ts">
	// How far coders agree, code by code (SPEC §8). Every figure comes from the core;
	// nothing is stored.
	import { Button } from "$lib/components/ui/button";
	import * as Table from "$lib/components/ui/table";
	import type {
		AgreementInfo,
		CodeAgreement,
		OverallAgreement,
		PairAgreement,
		Spread,
		Stat,
		Undefined,
	} from "$lib/core/types";
	import { messageOf } from "$lib/errors";
	import { count, moment } from "$lib/text";
	import CodebookPicker from "$lib/workspace/components/CodebookPicker.svelte";
	import CodeChip from "$lib/workspace/components/CodeChip.svelte";
	import LeftOutNote from "$lib/workspace/components/LeftOutNote.svelte";
	import ScopePicker from "$lib/workspace/components/ScopePicker.svelte";
	import type { ScopeKind, WorkspaceState } from "$lib/workspace/state.svelte";

	let { ws, onShowLeftOut }: { ws: WorkspaceState; onShowLeftOut: () => void } = $props();

	let scopeKind = $state<ScopeKind>("all");
	/** The coders ticked by hand; until then, everyone who coded a unit in scope. */
	let chosen = $state<string[] | null>(null);
	/** The code whose pairs of coders are shown. */
	let pairsOf = $state<string | null>(null);

	const scope = $derived(ws.scope(scopeKind));
	const coders = $derived(chosen ?? undefined);
	const result = $derived.by((): { info: AgreementInfo | null; error: string | null } => {
		try {
			return { info: ws.app.query({ query: "agreement", scope, coders }), error: null };
		} catch (e) {
			return { info: null, error: messageOf(e) };
		}
	});
	const compared = $derived(chosen ?? result.info?.coders ?? []);
	/** With two coders there is only one pair, whose figure is the code's. */
	const inPairs = $derived((result.info?.coders.length ?? 0) > 2);
	const pairs = $derived.by((): { pairs: PairAgreement[]; error: string | null } => {
		if (pairsOf === null || !inPairs) return { pairs: [], error: null };
		try {
			const query = { query: "agreement_pairs", scope, coders, code: pairsOf } as const;
			return { pairs: ws.app.query(query).pairs, error: null };
		} catch (e) {
			return { pairs: [], error: messageOf(e) };
		}
	});

	type Column = { key: keyof CodeAgreement & keyof OverallAgreement; label: string; n: string };
	const columns: Column[] = [
		{ key: "percent", label: "Percent agreement", n: "comparison" },
		{ key: "cohen", label: "Cohen's κ (mean)", n: "pair" },
		{ key: "fleiss", label: "Fleiss' κ", n: "unit" },
		{ key: "krippendorff", label: "Krippendorff's α", n: "unit" },
	];
	const overall: { key: "mean" | "min" | "max"; label: string }[] = [
		{ key: "mean", label: "Mean over codes" },
		{ key: "min", label: "Lowest" },
		{ key: "max", label: "Highest" },
	];
	const why: Record<Undefined, string> = {
		no_comparison: "nothing to compare",
		no_variation: "every judgement was the same",
	};

	/** Three decimals; percentages one. */
	const shown = (value: number, percent: boolean) =>
		percent ? `${(value * 100).toFixed(1)}%` : value.toFixed(3).replace(/^-(0\.000)$/, "$1");

	function toggleCoder(id: string) {
		chosen = compared.includes(id) ? compared.filter((c) => c !== id) : [...compared, id];
	}

	function path(id: string): string {
		const names: string[] = [];
		for (let at = ws.nodes.get(id)?.parent; at; at = ws.nodes.get(at)?.parent)
			names.unshift(ws.nodes.get(at)?.name ?? at);
		return names.join(" / ");
	}
</script>

{#snippet stat(s: Stat, unit: string, percent: boolean)}
	{#if s.value === null}
		<span data-testid="value">n/a</span>
		<span class="block text-xs text-muted-foreground" data-testid="why"
			>{s.undefined ? why[s.undefined] : ""}</span
		>
	{:else}
		<span class="tabular-nums" data-testid="value">{shown(s.value, percent)}</span>
		<span class="block text-xs text-muted-foreground" data-testid="n">{count(s.n, unit)}</span>
	{/if}
{/snippet}

{#snippet spread(s: Spread | null, key: "mean" | "min" | "max", percent: boolean)}
	{#if s === null}
		<span data-testid="value">n/a</span>
		<span class="block text-xs text-muted-foreground">no code has a value</span>
	{:else}
		<span class="tabular-nums" data-testid="value">{shown(s[key], percent)}</span>
		<span class="block text-xs text-muted-foreground" data-testid="n"
			>{count(s.codes, "code")}</span
		>
	{/if}
{/snippet}

<div class="flex flex-col gap-3">
	<div class="flex flex-wrap items-center gap-3 text-sm">
		<h2 class="text-base font-semibold">Agreement</h2>
		<ScopePicker {ws} bind:kind={scopeKind} />
		<CodebookPicker {ws} onChange={() => (pairsOf = null)} />
		<fieldset class="flex flex-wrap items-center gap-3">
			<legend class="sr-only">Coders compared</legend>
			{#each ws.coders as coder (coder.id)}
				<label class="flex items-center gap-1.5">
					<input
						type="checkbox"
						checked={compared.includes(coder.id)}
						onchange={() => toggleCoder(coder.id)}
					>
					{coder.name}
				</label>
			{/each}
		</fieldset>
		<Button
			class="ml-auto"
			variant="outline"
			size="sm"
			disabled={result.info === null}
			onclick={() => ws.run(() => ws.app.download({ export: "agreement", scope, coders }))}
			>Download CSV</Button
		>
	</div>

	{#if result.error}
		<p class="text-muted-foreground" role="alert">No figures: {result.error}.</p>
	{:else if result.info}
		{@const info = result.info}
		<p class="text-sm" data-testid="agreement-header">
			{count(info.in_scope, "unit")}: {info.in_scope - info.one_coder - info.no_coder} compared,
			{info.one_coder}
			not, because only one of these coders coded them, {info.no_coder} coded by none of them.
		</p>
		<LeftOutNote {ws} {scope} coders={chosen} onShow={onShowLeftOut} />
		<p class="text-sm" data-testid="exact-set">
			Whole codings identical:
			{#if info.exact_set.value === null}
				n/a (nothing to compare)
			{:else}
				{shown(info.exact_set.value, true)}
				of {count(info.exact_set.n, "comparison")}
			{/if}
		</p>
		<div class="overflow-x-auto rounded-lg border">
			<Table.Root data-testid="agreement">
				<Table.Header>
					<Table.Row>
						<Table.Head>Code</Table.Head>
						{#each columns as column (column.key)}
							<Table.Head>{column.label}</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each overall as row (row.key)}
						<Table.Row class="bg-muted/40" data-testid="overall-row" data-row={row.key}>
							<Table.Cell class="align-top font-medium">{row.label}</Table.Cell>
							{#each columns as column (column.key)}
								<Table.Cell class="align-top" data-testid={column.key}>
									{@render spread(info.overall[column.key], row.key, column.key === "percent")}
								</Table.Cell>
							{/each}
						</Table.Row>
					{/each}
					{#each info.codes as row (row.code)}
						{@const node = ws.nodes.get(row.code)}
						<Table.Row data-testid="agreement-row" data-code={row.code}>
							<Table.Cell class="align-top">
								<CodeChip name={node?.name ?? row.code} color={node?.color ?? null} />
								<span class="block text-xs text-muted-foreground">{path(row.code)}</span>
							</Table.Cell>
							{#each columns as column (column.key)}
								<Table.Cell class="align-top" data-testid={column.key}>
									{@render stat(row[column.key], column.n, column.key === "percent")}
									{#if column.key === "cohen" && inPairs}
										<Button
											variant="outline"
											size="xs"
											aria-expanded={pairsOf === row.code}
											aria-label={`Pairs of coders for ${node?.name ?? row.code}`}
											onclick={() => (pairsOf = pairsOf === row.code ? null : row.code)}
											>Pairs</Button
										>
									{/if}
								</Table.Cell>
							{/each}
						</Table.Row>
						{#if inPairs && pairsOf === row.code}
							<Table.Row data-testid="pairs">
								<Table.Cell colspan={columns.length + 1}>
									{#if pairs.error}
										<p class="text-destructive" role="alert">{pairs.error}</p>
									{/if}
									<ul class="flex flex-wrap gap-4 pl-4">
										{#each pairs.pairs as pair (`${pair.a} ${pair.b}`)}
											<li data-testid="pair">
												<span class="text-xs">{ws.nameOf(pair.a)} and {ws.nameOf(pair.b)}</span>
												<span class="block">{@render stat(pair.cohen, "unit", false)}</span>
											</li>
										{/each}
									</ul>
								</Table.Cell>
							</Table.Row>
						{/if}
					{:else}
						<Table.Row>
							<Table.Cell colspan={columns.length + 1} class="text-muted-foreground"
								>The codebook has no codes.</Table.Cell
							>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		<p class="max-w-prose text-xs text-muted-foreground">
			A coder who left a unit without any code counts as not having judged it.
			{#if ws.info.independent}
				Units are coded independently{ws.info.independent_decided
					? ` since ${moment(ws.info.independent_decided.t)}`
					: ""}: nobody was shown what others had said about a unit before they had coded it.
				Codings from before, or from a copy without this setting, were not necessarily made
				independently.
			{:else}
				Coders can see each other's codes here, so these figures describe agreement between codings
				that were not necessarily made independently.
			{/if}
		</p>
	{/if}
</div>
