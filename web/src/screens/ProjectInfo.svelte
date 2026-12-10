<script lang="ts">
	// The import recipe, the coders and every file in coders/ (SPEC §3.5).
	import ThemeSelect from "$lib/components/ThemeSelect.svelte";
	import { Badge } from "$lib/components/ui/badge";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import type { AppSession } from "$lib/session/app-session.svelte";

	let { app }: { app: AppSession } = $props();
	const info = $derived(app.query({ query: "project" }));
	const options = $derived(Object.entries(info.import.options));
</script>

<div class="flex flex-col gap-6">
	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{info.name}</h2></Card.Title>
			<Card.Description>{info.units} units · fields: {info.fields.join(", ")}</Card.Description>
		</Card.Header>
		<Card.Content>
			<Table.Root data-testid="coders">
				<Table.Header>
					<Table.Row><Table.Head>Coder</Table.Head><Table.Head>Units coded</Table.Head></Table.Row>
				</Table.Header>
				<Table.Body>
					{#each info.coders as coder (coder.id)}
						<Table.Row>
							<Table.Cell>{coder.name}{coder.id === app.coderId ? " (you)" : ""}</Table.Cell>
							<Table.Cell>{coder.units_coded}</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>Files in coders/</h2></Card.Title>
			<Card.Description
				>Copies marked redundant hold nothing the main file lacks: they are safe to delete by hand.</Card.Description
			>
		</Card.Header>
		<Card.Content>
			<Table.Root data-testid="files">
				<Table.Header>
					<Table.Row
						><Table.Head>File</Table.Head><Table.Head>Coder</Table.Head
						><Table.Head>Status</Table.Head></Table.Row
					>
				</Table.Header>
				<Table.Body>
					{#each info.files as file (file.name)}
						<Table.Row>
							<Table.Cell class="font-mono text-xs">{file.name}</Table.Cell>
							<Table.Cell>{file.coder ?? "—"}</Table.Cell>
							<Table.Cell>
								{file.status}
								{#if file.redundant}
									<Badge variant="secondary" class="ml-2">redundant</Badge>
								{/if}
								{#if file.detail}
									<span class="block text-xs text-muted-foreground">{file.detail}</span>
								{/if}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header><Card.Title><h2>Import</h2></Card.Title></Card.Header>
		<Card.Content class="flex flex-col gap-1 text-sm">
			<p>Importer: {info.import.importer}</p>
			{#each info.import.sources as source (source.name)}
				<p>
					Source: {source.name} ({source.size}
					bytes, modified {new Date(source.modified).toLocaleString()})
				</p>
			{/each}
			{#each options as [ key, value ] (key)}
				<p>{key}: {Array.isArray(value) ? value.join(", ") || "none" : String(value)}</p>
			{/each}
			<p>Created {new Date(info.created).toLocaleString()} with version {info.app}.</p>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>This browser</h2></Card.Title>
			<Card.Description>For you only; not part of the project.</Card.Description>
		</Card.Header>
		<Card.Content><ThemeSelect /></Card.Content>
	</Card.Root>
</div>
