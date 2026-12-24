<script lang="ts">
	// The wizard's first step: where the project is kept.
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import type { OpenedProject } from "$lib/session/project";
	import type { Destination } from "./destination.svelte";

	let {
		destination,
		onOpen,
	}: { destination: Destination; onOpen: (project: OpenedProject) => void } = $props();

	async function openInstead() {
		const project = await destination.openInstead();
		if (project) onOpen(project);
	}
</script>

<Card.Root>
	<Card.Header>
		<Card.Title>1. Destination</Card.Title>
		<Card.Description>
			{#if destination.folders && destination.keeps}
				Where the project is kept. This can be changed later by opening its .zip or its folder.
			{:else if destination.folders}
				An empty folder for the project. It is shared with your team however you like.
			{:else}
				The project is kept in this browser. When it is created, you can download it as one .zip
				file to share with your team.
			{/if}
		</Card.Description>
	</Card.Header>
	{#if destination.folders}
		<Card.Content class="flex flex-col gap-3">
			{#if destination.keeps}
				<fieldset class="flex flex-col gap-3" aria-label="Destination">
					<label class="flex items-start gap-3">
						<input
							type="radio"
							name="place"
							value="browser"
							bind:group={destination.place}
							class="mt-1"
						>
						<span>
							<span class="font-medium">In this browser</span>
							<span class="block text-sm text-muted-foreground"
								>You share it with your team as one .zip file.</span
							>
						</span>
					</label>
					<label class="flex items-start gap-3">
						<input
							type="radio"
							name="place"
							value="folder"
							bind:group={destination.place}
							class="mt-1"
						>
						<span>
							<span class="font-medium">In a folder</span>
							<span class="block text-sm text-muted-foreground"
								>For a folder your team shares, such as a synced one: everyone's work appears by
								itself.</span
							>
						</span>
					</label>
				</fieldset>
			{/if}
			{#if destination.place === "folder"}
				<div class="flex items-center gap-3">
					<Button variant="outline" onclick={() => destination.choose()}
						>Choose an empty folder</Button
					>
					{#if destination.folder}
						<span data-testid="destination">{destination.folder.handle.name}</span>
					{/if}
				</div>
				{#if destination.error}
					<Alert.Root variant="destructive" role="alert">
						<Alert.Description>{destination.error.message}</Alert.Description>
						{#if destination.error.isProject}
							<Button variant="outline" size="sm" class="mt-2 w-fit" onclick={openInstead}
								>Open it instead</Button
							>
						{/if}
					</Alert.Root>
				{/if}
			{/if}
		</Card.Content>
	{/if}
</Card.Root>
