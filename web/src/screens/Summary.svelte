<script lang="ts">
	// How many units carry each code (SPEC §9), for one coder or the consensus.
	import { Button } from "$lib/components/ui/button";
	import * as Table from "$lib/components/ui/table";
	import type { Scope } from "$lib/core/types/Scope";
	import type { SummaryInfo } from "$lib/core/types/SummaryInfo";
	import CodebookPicker from "$lib/workspace/components/CodebookPicker.svelte";
	import ScopePicker from "$lib/workspace/components/ScopePicker.svelte";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let { ws, fields }: { ws: WorkspaceState; fields: string[] } = $props();

	let scopeKind = $state<Scope["kind"]>("all");
	let source = $state("me");
	let byField = $state("");

	/** The same question for the table and for the CSV. */
	const question = $derived({
		scope: ws.scope(scopeKind),
		source,
		by_field: byField || undefined,
	});
	const result = $derived.by((): { info: SummaryInfo | null; error: string | null } => {
		try {
			return { info: ws.app.query({ query: "summary", ...question }), error: null };
		} catch (e) {
			return { info: null, error: e instanceof Error ? e.message : String(e) };
		}
	});

	const selectClass = "h-8 rounded-lg border border-input bg-transparent px-2 text-sm";
	const percent = (n: number, of: number) => (of === 0 ? "" : `${((100 * n) / of).toFixed(1)}%`);
</script>

<div class="flex flex-col gap-3">
	<div class="flex flex-wrap items-center gap-3 text-sm">
		<h2 class="text-base font-semibold">Summary</h2>
		<ScopePicker {ws} bind:kind={scopeKind} />
		<CodebookPicker {ws} />
		<div class="flex items-center gap-1.5">
			<label for="summary-source">Codes of</label>
			<select id="summary-source" class={selectClass} bind:value={source}>
				<option value="me">{ws.nameOf(ws.app.coderId)} (you)</option>
				{#each ws.coders.filter((c) => c.id !== ws.app.coderId) as coder (coder.id)}
					<option value={coder.id}>{coder.name}</option>
				{/each}
				<option value="consensus">Consensus</option>
			</select>
		</div>
		<div class="flex items-center gap-1.5">
			<label for="summary-field">By field</label>
			<select id="summary-field" class={selectClass} bind:value={byField}>
				<option value="">(none)</option>
				{#each fields as field (field)}
					<option value={field}>{field}</option>
				{/each}
			</select>
		</div>
		<Button
			class="ml-auto"
			variant="outline"
			size="sm"
			disabled={result.info === null}
			onclick={() => ws.run(() => ws.app.download({ export: "summary", ...question }))}
			>Download CSV</Button
		>
	</div>

	{#if result.error}
		<p class="text-destructive" role="alert">{result.error}</p>
	{:else if result.info}
		{@const info = result.info}
		<p class="text-sm" data-testid="summary-header">
			{info.coded}
			of {info.in_scope} units are coded. Percentages are of those {info.coded}.
		</p>
		<div class="overflow-x-auto rounded-lg border">
			<Table.Root data-testid="summary">
				<Table.Header>
					<Table.Row>
						<Table.Head>Code</Table.Head>
						<Table.Head class="text-right">Units</Table.Head>
						<Table.Head class="text-right">Share</Table.Head>
						{#each info.values as value (value)}
							<Table.Head
								class="max-w-40 truncate text-right"
								title={value}
								data-testid="value-head"
								>{value.trim() === "" ? "(empty)" : value}</Table.Head
							>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each info.rows as row (row.id)}
						{@const node = ws.nodes.get(row.id)}
						<Table.Row data-testid="summary-row" data-kind={node?.kind}>
							<Table.Cell>
								<span
									class="flex items-center gap-2 {node?.kind === 'group' ? 'font-medium' : ''}"
									style:padding-left={`${(node?.depth ?? 0) * 1.25}rem`}
								>
									<span
										class="size-2.5 shrink-0 rounded-full border"
										style:background-color={node?.color ?? "var(--muted)"}
										aria-hidden="true"
									></span>
									<span data-testid="name">{node?.name ?? row.id}</span>
									{#if node?.kind === "group"}
										<span class="text-xs font-normal text-muted-foreground">any code in it</span>
									{/if}
								</span>
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums" data-testid="total"
								>{row.total}</Table.Cell
							>
							<Table.Cell class="text-right tabular-nums" data-testid="share"
								>{percent(row.total, info.coded)}</Table.Cell
							>
							{#each row.by_value as n, i (i)}
								<Table.Cell class="text-right tabular-nums" data-testid="by-value">{n}</Table.Cell>
							{/each}
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell colspan={3} class="text-muted-foreground"
								>The codebook has no codes.</Table.Cell
							>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	{/if}
</div>
