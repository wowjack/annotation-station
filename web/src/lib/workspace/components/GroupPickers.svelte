<script lang="ts">
	// Walking the units group by group (SPEC §4.8): a picker for each field the setup groups
	// by, with buttons for the previous and the next value, and one to swap it with the field
	// before it. Only this coder's screen changes.
	import { Button } from "$lib/components/ui/button";
	import type { ValueInfo } from "$lib/core/types/ValueInfo";
	import { shownValue, type WorkspaceState } from "../state.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const pickers = $derived(
		ws.groupFields.map((field) => {
			const values = ws.groupValues(field);
			const chosen = ws.narrow[field];
			// A value can go while it is chosen, for example once everything with it is coded
			// under "no codes".
			if (chosen !== undefined && !values.some((v) => v.value === chosen))
				return { field, values: [{ value: chosen, units: 0 }, ...values], at: 0 };
			return { field, values, at: values.findIndex((v) => v.value === chosen) };
		}),
	);

	const label = (v: ValueInfo) =>
		`${shownValue(v.value)} – ${v.units} ${v.units === 1 ? "unit" : "units"}`;
</script>

{#if pickers.length > 0 && !ws.result.error}
	<div class="flex flex-wrap items-center gap-x-3 gap-y-2" role="group" aria-label="Show only">
		{#each pickers as { field, values, at }, level (field)}
			{#if level > 0}
				<Button
					variant="ghost"
					size="xs"
					aria-label={`Go by ${field} before ${ws.groupFields[level - 1]}`}
					title={`Go by ${field} before ${ws.groupFields[level - 1]}`}
					onclick={() => ws.raiseGroup(level)}
					>⇄</Button
				>
			{/if}
			<div class="flex items-center gap-1" data-testid="group-picker" data-field={field}>
				<label for={`pick-${level}`}>{field}</label>
				<Button
					variant="outline"
					size="xs"
					aria-label={`Previous ${field}`}
					disabled={at <= 0}
					onclick={() => ws.choose(field, values[at - 1]?.value ?? null)}
					>‹</Button
				>
				<!-- By index: an empty value is a value too, not "All". -->
				<select
					id={`pick-${level}`}
					class="h-8 max-w-64 rounded-lg border border-input bg-transparent px-2 text-sm"
					value={String(at)}
					onchange={(e) => ws.choose(field, values[Number(e.currentTarget.value)]?.value ?? null)}
				>
					<option value="-1">All ({values.length})</option>
					{#each values as v, i (v.value)}
						<option value={String(i)}>{label(v)}</option>
					{/each}
				</select>
				<Button
					variant="outline"
					size="xs"
					aria-label={`Next ${field}`}
					disabled={at >= values.length - 1}
					onclick={() => ws.choose(field, values[at + 1]?.value ?? null)}
					>›</Button
				>
			</div>
		{/each}
	</div>
{/if}
