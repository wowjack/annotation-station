<script lang="ts">
	// The exports of the whole project (SPEC §10). Agreement and summaries are exported
	// from their own screens.
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import type { ExportRequest } from "$lib/core/types/ExportRequest";
	import { messageOf } from "$lib/errors";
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
	];
	let error = $state<string | null>(null);

	function attempt(download: () => void) {
		error = null;
		try {
			download();
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<Dialog.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content class="sm:max-w-lg">
		<Dialog.Header>
			<Dialog.Title>Export</Dialog.Title>
			<Dialog.Description>
				The project file holds everything. The others hold what counts now: merged codes as the code
				they were merged into, deleted codes left out. They all contain study data: keep them safe.
				{#if ws.info.independent}
					<span data-testid="everybodys"
						>They have everybody's codes, also on units that you have not coded yet.</span
					>
				{/if}
			</Dialog.Description>
		</Dialog.Header>
		{#if error}
			<p class="text-sm text-destructive" role="alert">{error}</p>
		{/if}
		<section
			class="flex items-start gap-3 rounded-lg border p-3 text-sm"
			aria-label="The whole project"
		>
			<div class="flex flex-1 flex-col gap-1">
				<span
					><span class="font-medium">Project</span>
					<span class="text-muted-foreground">(.zip)</span></span
				>
				<span class="text-muted-foreground">
					Everything in one file: the data, the codebook and everyone's work. Keep it as a backup,
					or send it to your teammates. They open it on their home screen. It says that you made it,
					and when.
				</span>
				<!-- The work is only in this browser until it is downloaded (SPEC §11). -->
				<span class="font-medium" data-testid="download-status" role="status"
					>{ws.app.undownloaded
						? "You have changes that are not downloaded."
						: "Nothing of yours has changed since your last download."}</span
				>
				{#if mayDeleteStoredData()}
					<span class="font-medium" data-testid="eviction"
						>Safari may delete this site's stored data after seven days without use: download the
						project at the end of every session.</span
					>
				{/if}
			</div>
			<Button
				variant={ws.app.undownloaded ? "default" : "outline"}
				size="sm"
				aria-label="Download project"
				onclick={() => attempt(() => ws.app.downloadProject())}
				>Download</Button
			>
		</section>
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
	</Dialog.Content>
</Dialog.Root>
