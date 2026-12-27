<script lang="ts">
	// What an import would make: how many units, what it leaves out, and the first units.
	import * as Alert from "$lib/components/ui/alert";
	import * as Table from "$lib/components/ui/table";
	import type { Preview } from "$lib/core/types/Preview";

	let { preview }: { preview: Preview } = $props();
</script>

<p data-testid="preview-total">
	{preview.total}
	units, fields: {preview.fields.join(", ")}.
	{#each preview.skipped as s (s.reason)}
		Skipped {s.count} {s.reason}.
	{/each}
</p>
{#each preview.warnings as warning, i (i)}
	<Alert.Root><Alert.Description>{warning}</Alert.Description></Alert.Root>
{/each}
<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrolls by keyboard) -->
<div
	class="max-h-96 overflow-auto rounded-lg border"
	role="region"
	aria-label="Preview of the first units"
	tabindex="0"
>
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>Unit id</Table.Head>
				{#each preview.fields as field (field)}
					<Table.Head>{field}</Table.Head>
				{/each}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each preview.units as unit (unit.id)}
				<Table.Row>
					<Table.Cell class="font-mono text-xs">{unit.id}</Table.Cell>
					{#each unit.values as value, i (i)}
						<Table.Cell class="max-w-64 truncate whitespace-pre-wrap">{value}</Table.Cell>
					{/each}
				</Table.Row>
			{/each}
		</Table.Body>
	</Table.Root>
</div>
