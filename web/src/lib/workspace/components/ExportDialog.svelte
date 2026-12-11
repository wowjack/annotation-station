<script lang="ts">
	// The exports of the whole project (SPEC §10). Agreement and summaries are exported
	// from their own screens.
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import type { ExportRequest } from "$lib/core/types/ExportRequest";
	import { now } from "$lib/session/entropy";
	import { mayDeleteStoredData } from "$lib/storage/capabilities";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, onClose }: { ws: WorkspaceState; onClose: () => void } = $props();

	const exports: { label: string; file: string; about: string; request: () => ExportRequest }[] = [
		{
			label: "Codes",
			file: "codes.csv",
			about: "One row per applied code, for every coder and the consensus. For analysis scripts.",
			request: () => ({ export: "codes" }),
		},
		{
			label: "Workbook",
			file: "annotations.xlsx",
			about:
				"The same rows and the codebook, as two sheets. For spreadsheet programs: they can take a code or unit id starting with = in a CSV for a formula, but not here.",
			request: () => ({ export: "workbook", created_ms: now() }),
		},
		{
			label: "Codebook",
			file: "codebook.json",
			about: "Groups, codes, descriptions and colors, to import into another project.",
			request: () => ({ export: "codebook" }),
		},
		{
			label: "Project bundle",
			file: ".zip",
			about: "The whole project folder in one file, for backup or handing over.",
			request: () => ({ export: "bundle" }),
		},
	];
	const unreadable = $derived(
		ws.app
			.query({ query: "project" })
			.files.filter((f) => f.status !== "ok")
			.map((f) => f.name),
	);
	let error = $state<string | null>(null);

	function attempt(download: () => void) {
		error = null;
		try {
			download();
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		}
	}
</script>

<Dialog.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content class="sm:max-w-lg">
		<Dialog.Header>
			<Dialog.Title>Export</Dialog.Title>
			<Dialog.Description>
				Codes, workbook and codebook hold what counts now: merged codes as the code they were merged
				into, deleted codes left out. The bundle holds everything. Keep these files as safe as the
				project folder.
			</Dialog.Description>
		</Dialog.Header>
		{#if error}
			<p class="text-sm text-destructive" role="alert">{error}</p>
		{/if}
		{#if ws.app.private}
			<!-- Firefox/Safari mode (SPEC §11): the work is in this browser until it is downloaded. -->
			<section
				class="flex items-start gap-3 rounded-lg border p-3 text-sm"
				aria-label="Share your work"
				data-testid="working-copy"
			>
				<div class="flex-1">
					<span class="font-medium">My coder file</span>
					<span class="text-muted-foreground">({ws.app.coderId}.json)</span>
					<span class="block" data-testid="download-status" role="status"
						>{ws.app.undownloaded
							? "You have changes that are not downloaded."
							: "Nothing of yours has changed since your last download."}</span
					>
					<span class="block text-muted-foreground">
						Your work is kept in this browser. To share it, put this file into the project's
						<code>coders/</code>
						folder, replacing the one there. To see your teammates' newer work, close the project
						and open its folder again; nothing you did here is lost by that.
					</span>
					{#if mayDeleteStoredData()}
						<span class="block font-medium" data-testid="eviction"
							>Safari may delete this site's stored data after seven days without use: download your
							coder file at the end of every session.</span
						>
					{/if}
				</div>
				<Button
					variant={ws.app.undownloaded ? "default" : "outline"}
					size="sm"
					aria-label="Download my coder file"
					onclick={() => attempt(() => ws.app.downloadOwnFile())}
					>Download</Button
				>
			</section>
		{/if}
		<ul class="flex flex-col gap-3">
			{#each exports as item (item.label)}
				<li class="flex items-start gap-3">
					<div class="flex-1 text-sm">
						<span class="font-medium">{item.label}</span>
						<span class="text-muted-foreground">({item.file})</span>
						<span class="block text-muted-foreground">{item.about}</span>
					</div>
					<Button
						variant="outline"
						size="sm"
						aria-label={`Download ${item.label}`}
						onclick={() => attempt(() => ws.app.download(item.request()))}
						>Download</Button
					>
				</li>
			{/each}
		</ul>
		{#if unreadable.length > 0}
			<p
				class="text-sm text-amber-700 dark:text-amber-400"
				role="alert"
				data-testid="not-in-bundle"
			>
				These files in coders/ cannot be read, so every export has at most an earlier version of
				what is in them:
				{unreadable.join(", ")}.
			</p>
		{/if}
	</Dialog.Content>
</Dialog.Root>
