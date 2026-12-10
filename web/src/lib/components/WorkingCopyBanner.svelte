<script lang="ts">
	// Firefox/Safari mode (SPEC §11): the work is in this browser until it is downloaded.
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { mayDeleteStoredData } from "$lib/storage/capabilities";

	let { app }: { app: AppSession } = $props();
	const evicts = mayDeleteStoredData();
</script>

<Alert.Root data-testid="working-copy" role="region" aria-label="Working copy">
	<Alert.Description class="flex flex-wrap items-center gap-x-4 gap-y-1">
		<p class="min-w-64 flex-1">
			<span class="text-foreground"
				>Your work is stored in this browser until you download it.</span
			>
			<span
				class={app.undownloaded ? "font-medium text-foreground" : ""}
				data-testid="download-status"
				role="status"
				>{app.undownloaded
					? "You have changes that are not downloaded."
					: "Nothing of yours has changed since your last download."}</span
			>
			{#if evicts}
				<span class="font-medium text-foreground" data-testid="eviction"
					>Safari may delete this site's stored data after seven days without use: download your
					coder file at the end of every session.</span
				>
			{/if}
		</p>
		<div class="flex flex-wrap gap-2">
			<Button
				variant={app.undownloaded ? "default" : "outline"}
				size="sm"
				onclick={() => app.downloadOwnFile()}
				>Download my coder file</Button
			>
			<Button variant="outline" size="sm" onclick={() => app.download({ export: "bundle" })}
				>Download project</Button
			>
		</div>
		<details class="w-full">
			<summary class="w-fit cursor-pointer">How to share your work and see your team's</summary>
			<p>
				Put your coder file into the project's <code>coders/</code> folder, replacing the one that
				is there. To see your teammates' newer work, close the project and open its folder again;
				nothing you did here is lost by that.
			</p>
		</details>
	</Alert.Description>
</Alert.Root>
