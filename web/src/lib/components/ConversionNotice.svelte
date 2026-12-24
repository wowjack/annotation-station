<script lang="ts">
	// Told before working in a project from an earlier major version (SPEC §3.8): what changed,
	// what converting leaves behind, and where the files as they were are kept.
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { download } from "$lib/download";
	import { messageOf } from "$lib/errors";
	import { type Conversion, originalsFile } from "$lib/session/conversion";

	let {
		name,
		conversion,
		onContinue,
		onCancel,
	}: {
		/** The project's name. */
		name: string;
		conversion: Conversion;
		onContinue: () => void;
		onCancel: () => void;
	} = $props();

	const report = $derived(conversion.report);
	let error = $state<string | null>(null);

	function save() {
		error = null;
		try {
			download(originalsFile(name, report.oldest, conversion.originals));
		} catch (e) {
			error = messageOf(e);
		}
	}
</script>

<Card.Root data-testid="conversion-notice">
	<Card.Header>
		<Card.Title><h1>Made with an earlier version</h1></Card.Title>
		<Card.Description>{name}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-4 text-sm">
		<p>
			This project was made with Annotation Station {report.oldest}. This is version {report.app}.
			Files that this version saves can no longer be opened by version {report.oldest}.
		</p>
		{#each report.notes as release (release.version)}
			<section aria-labelledby={`changes-${release.version}`}>
				<h2 id={`changes-${release.version}`} class="font-medium">
					What changed in version {release.version}
				</h2>
				<ul class="list-disc pl-5">
					{#each release.notes as note, i (i)}
						<li>{note}</li>
					{/each}
				</ul>
			</section>
		{/each}
		{#if report.losses.length > 0}
			<section aria-labelledby="not-kept">
				<h2 id="not-kept" class="font-medium">Not kept when converting</h2>
				<ul class="list-disc pl-5" data-testid="conversion-losses">
					{#each report.losses as loss, i (i)}
						<li>{loss.name}: {loss.what}</li>
					{/each}
				</ul>
			</section>
		{/if}
		{#if conversion.kept}
			<p>
				The files as they were are kept in this browser. You can download them now, or later from
				Project info.
			</p>
		{:else}
			<Alert.Root variant="destructive" role="alert">
				<Alert.Description>
					This browser could not keep the files as they were. Download them now to keep a copy.
				</Alert.Description>
			</Alert.Root>
		{/if}
		{#if error}
			<Alert.Root variant="destructive" role="alert"
				><Alert.Description>{error}</Alert.Description></Alert.Root
			>
		{/if}
		<div class="flex flex-wrap gap-3">
			<Button onclick={onContinue}>Open and convert</Button>
			<Button variant="outline" onclick={save}>Download the files as they were (.zip)</Button>
			<Button variant="ghost" onclick={onCancel}>Cancel</Button>
		</div>
	</Card.Content>
</Card.Root>
