<script lang="ts">
	// Problems that need attention, as persistent banners (web/ARCHITECTURE.md §5.3).
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import type { AppSession } from "$lib/session/app-session.svelte";

	let { app }: { app: AppSession } = $props();

	const info = $derived(app.query({ query: "project" }));
	const name = (id: string) => info.coders.find((c) => c.id === id)?.name ?? id;
	const ahead = $derived(
		info.flags.flatMap((f) =>
			f.kind === "clock_ahead" ? [{ coder: f.coder, hours: Math.round(f.by_ms / 3_600_000) }] : [],
		),
	);
</script>

<div class="flex flex-col gap-2">
	{#if app.save.error !== null}
		<Alert.Root variant="destructive" role="alert" data-testid="banner-not-saved">
			<Alert.Title>Not saved</Alert.Title>
			<Alert.Description>
				Your last changes could not be stored in this browser ({app.save.error}). They are kept in
				this tab, and saving is tried again every few seconds. Download the project to keep them
				safe.
			</Alert.Description>
			<Button
				variant="outline"
				size="sm"
				class="mt-2 w-fit"
				onclick={() => app.download({ export: "bundle" })}
				>Download the project</Button
			>
		</Alert.Root>
	{/if}
	{#each ahead as clock (clock.coder)}
		<Alert.Root>
			<Alert.Description>
				The clock of {name(clock.coder)}'s computer is about {clock.hours} hours ahead. Edits still
				combine correctly, but times shown may be off.
			</Alert.Description>
		</Alert.Root>
	{/each}
</div>
