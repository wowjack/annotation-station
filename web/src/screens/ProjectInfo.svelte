<script lang="ts">
	// The import recipe, the coders and every file in coders/ (SPEC §3.5).
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import { coreVersion } from "$lib/core";
	import { download } from "$lib/download";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { originalsFile } from "$lib/session/conversion";
	import { type Backup, deleteBackups, listBackups } from "$lib/storage/backups";
	import SetupEditor from "$lib/workspace/components/SetupEditor.svelte";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let { app, ws }: { app: AppSession; ws: WorkspaceState } = $props();
	const info = $derived(app.query({ query: "project" }));
	const options = $derived(Object.entries(info.import.options));
	const setup = $derived(info.setup);
	let editing = $state(false);

	const order = $derived(
		setup.order.kind === "sorted"
			? setup.order.keys.map((k) => `${k.field}${k.descending ? " (descending)" : ""}`).join(", ")
			: setup.order.kind === "shuffled"
				? "shuffled"
				: "as imported",
	);

	const LAYOUTS = { focus: "one at a time", list: "a list", table: "a table" };
	/** The layout and the filters everybody starts with, in words. */
	const startsWith = $derived.by(() => {
		const filters = setup.filters ?? [];
		if (filters.length === 0) return `${LAYOUTS[setup.layout]}, every unit`;
		const view = { ...ws.everything, filters };
		const words = app.query({ query: "page", view, page: 0 }).filters.join("; ");
		return `${LAYOUTS[setup.layout]}, units where: ${words}`;
	});

	// The files as they were before this app converted them from an earlier major version.
	let backups = $state.raw<Backup[]>([]);
	let backupError = $state<string | null>(null);
	async function refreshBackups() {
		try {
			backups = await listBackups(app.project.projectId);
		} catch {
			backups = [];
		}
	}
	$effect(() => {
		void refreshBackups();
	});

	async function saveBackup(backup: Backup) {
		backupError = null;
		try {
			download(originalsFile(info.name, backup.version, await backup.files()));
		} catch (e) {
			backupError = e instanceof Error ? e.message : String(e);
		}
	}

	async function removeBackup(backup: Backup) {
		const question = `Delete the files from version ${backup.version} kept in this browser? Download them first if you may need them.`;
		if (!confirm(question)) return;
		backupError = null;
		try {
			await deleteBackups(app.project.projectId, backup.version);
		} catch (e) {
			backupError = e instanceof Error ? e.message : String(e);
		}
		await refreshBackups();
	}

	/** Makes a code, at the top level, for every name in the data that no code has. */
	function addUnmatched() {
		ws.run(() => {
			for (const name of info.unmatched_codes)
				app.execute({ command: "create_node", kind: "code", name });
		});
	}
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
			<Card.Title><h2>What the columns are for</h2></Card.Title>
			<Card.Description>
				Part of the project, the same for everybody.
				{#if info.setup_by && info.setup_t}
					Last changed by {ws.nameOf(info.setup_by)}, {new Date(info.setup_t).toLocaleString()}.
				{/if}
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-1 text-sm" data-testid="setup">
			<p>Group by: {setup.group_by.join(", then ") || "nothing"}</p>
			<p>Order: {order}</p>
			<p>Shown: {setup.show.map((f) => f.field).join(", ")}</p>
			<p>Codes: {setup.codes ? `${setup.codes.field}, as "${setup.codes.label}"` : "none"}</p>
			<p>Everybody starts with: {startsWith}</p>
			{#if info.unmatched_codes.length > 0}
				<div class="flex flex-col items-start gap-1 text-warning" data-testid="unmatched">
					<p>In the data, but no code is called that: {info.unmatched_codes.join(", ")}.</p>
					<Button variant="outline" size="xs" onclick={addUnmatched}
						>Add them to the codebook</Button
					>
				</div>
			{/if}
			<Button class="mt-2 w-fit" variant="outline" size="sm" onclick={() => (editing = true)}
				>Change…</Button
			>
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
			<p>
				Created {new Date(info.created).toLocaleString()} with version {info.app}. This is version
				{coreVersion()}.
			</p>
		</Card.Content>
	</Card.Root>

	{#if backups.length > 0}
		<Card.Root data-testid="backups">
			<Card.Header>
				<Card.Title><h2>Kept from earlier versions</h2></Card.Title>
				<Card.Description>
					This project's files as they were before this version of Annotation Station converted
					them. They are kept only in this browser.
				</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-2 text-sm">
				{#each backups as backup (backup.version)}
					<div class="flex flex-wrap items-center gap-3">
						<span>Made with version {backup.version}</span>
						<Button
							size="sm"
							variant="outline"
							onclick={() => saveBackup(backup)}
							aria-label={`Download the files from version ${backup.version}`}
							>Download (.zip)</Button
						>
						<Button
							size="sm"
							variant="ghost"
							onclick={() => removeBackup(backup)}
							aria-label={`Delete the files from version ${backup.version}`}
							>Delete</Button
						>
					</div>
				{/each}
				{#if backupError}
					<p class="text-destructive" role="alert">{backupError}</p>
				{/if}
			</Card.Content>
		</Card.Root>
	{/if}
</div>

{#if editing}
	<SetupEditor {ws} onClose={() => (editing = false)} />
{/if}
