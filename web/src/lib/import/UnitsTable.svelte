<script lang="ts">
	// The first units that an import would make.
	import * as Table from "$lib/components/ui/table";
	import type { PreviewUnit } from "$lib/core/types/PreviewUnit";

	let { fields, units, label }: { fields: string[]; units: PreviewUnit[]; label: string } =
		$props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrolls by keyboard) -->
<div class="max-h-96 overflow-auto rounded-lg border" role="region" aria-label={label} tabindex="0">
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>Unit id</Table.Head>
				{#each fields as field (field)}
					<Table.Head>{field}</Table.Head>
				{/each}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each units as unit (unit.id)}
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
