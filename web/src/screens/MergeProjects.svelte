<script lang="ts">
	// Two copies of a project that were coded apart, as one new file (SPEC §3.7). The core
	// merges them, or says everything that stands in the way; nothing is kept here.
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import { download } from "$lib/download";
	import { messageOf } from "$lib/errors";
	import { combineBundles } from "$lib/session/working-copy";
	import { count } from "$lib/text";

	let { onClose }: { onClose: () => void } = $props();

	let first = $state.raw<File | null>(null);
	let second = $state.raw<File | null>(null);
	let merged = $state.raw<Awaited<ReturnType<typeof combineBundles>> | null>(null);
	let error = $state<string | null>(null);
	let busy = $state(false);

	/** Another file: what was said about the last two no longer holds. */
	function choose(which: "first" | "second", file: File | null) {
		if (which === "first") first = file;
		else second = file;
		merged = null;
		error = null;
	}

	async function merge() {
		if (!first || !second) return;
		busy = true;
		merged = null;
		error = null;
		try {
			merged = await combineBundles(first, second);
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}
</script>

{#snippet input(which: "first" | "second", label: string)}
	<div class="flex flex-col gap-1.5">
		<Label for={`merge-${which}`}>{label}</Label>
		<Input
			id={`merge-${which}`}
			type="file"
			accept=".zip,application/zip"
			disabled={busy}
			onchange={(e) => choose(which, e.currentTarget.files?.[0] ?? null)}
		/>
	</div>
{/snippet}

<Dialog.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content class="sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>Merge two projects</Dialog.Title>
			<Dialog.Description>
				For two copies of one project that different reviewers coded. You get a new file with
				everyone's work. If anything in either copy would be changed or lost, nothing is merged and
				you are told why.
			</Dialog.Description>
		</Dialog.Header>
		{@render input("first", "First project (.zip)")}
		{@render input("second", "Second project (.zip)")}

		{#if error}
			<Alert.Root variant="destructive" role="alert">
				<Alert.Title>Not merged</Alert.Title>
				<Alert.Description class="break-words whitespace-pre-line">{error}</Alert.Description>
			</Alert.Root>
		{/if}
		{#if merged}
			<div class="flex flex-col gap-2 text-sm" role="status" data-testid="merged">
				<p class="font-medium">"{merged.report.project}" now has the work of:</p>
				<ul class="flex flex-col gap-1">
					{#each merged.report.coders as coder (coder.id)}
						<li>
							{coder.name}: {count(coder.units_coded, "unit")} coded
							<span class="text-muted-foreground">(from {coder.from.join(" and ")})</span>
						</li>
					{/each}
				</ul>
				{#each merged.report.notes as note (note)}
					<p>{note}</p>
				{/each}
				<p class="text-muted-foreground">
					Download the merged project, then open it with "Open project (.zip)". The two files stay
					as they are.
				</p>
			</div>
		{/if}

		<div class="flex gap-2">
			{#if merged}
				{@const { file } = merged}
				<Button onclick={() => download(file)}>Download merged project</Button>
			{:else}
				<Button onclick={merge} disabled={busy || !first || !second}>Merge</Button>
			{/if}
			<Button variant="ghost" onclick={onClose}>Close</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
