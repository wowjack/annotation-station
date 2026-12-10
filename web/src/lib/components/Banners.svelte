<script lang="ts">
	// Problems that need attention, as persistent banners (web/ARCHITECTURE.md §5.5).
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
	import { blockMessage } from "./save-status";
	import WorkingCopyBanner from "./WorkingCopyBanner.svelte";

	let { app }: { app: AppSession } = $props();

	const info = $derived(app.query({ query: "project" }));
	const own = $derived(`${app.coderId}.json`);
	const unusable = $derived(info.files.filter((f) => f.status !== "ok" && f.name !== own));
	const name = (id: string) => info.coders.find((c) => c.id === id)?.name ?? id;
	const ahead = $derived(
		info.flags.flatMap((f) =>
			f.kind === "clock_ahead" ? [{ coder: f.coder, hours: Math.round(f.by_ms / 3_600_000) }] : [],
		),
	);

	async function reconnect() {
		const store = app.project.store;
		if (store instanceof DirectoryHandleStore) {
			await store.handle.requestPermission({ mode: "readwrite" });
		}
		await app.syncNow();
	}
</script>

<div class="flex flex-col gap-2">
	{#if app.private}
		<WorkingCopyBanner {app} />
	{/if}
	{#if app.save.status === "not_saved"}
		<Alert.Root variant="destructive" role="alert" data-testid="banner-not-saved">
			<Alert.Title>Not saved</Alert.Title>
			<Alert.Description>
				{#if app.save.permissionLost}
					The browser no longer allows writing to the project folder. Your changes are kept in this
					tab.
				{:else}
					Your file could not be written ({app.save.writeError ?? "error"}). Your changes are kept
					in this tab and saving is retried every few seconds.
				{/if}
			</Alert.Description>
			{#if app.save.permissionLost}
				<Button variant="outline" size="sm" class="mt-2 w-fit" onclick={reconnect}
					>Reconnect</Button
				>
			{/if}
		</Alert.Root>
	{/if}
	{#if app.save.status === "blocked" && app.blockAcknowledged && app.save.blocked}
		<Alert.Root variant="destructive" role="alert" data-testid="banner-blocked">
			<Alert.Title>Saving is blocked</Alert.Title>
			<Alert.Description
				>{blockMessage(app.save.blocked, own)}
				Your changes are kept in this tab only.</Alert.Description
			>
		</Alert.Root>
	{/if}
	{#each unusable as file (file.name)}
		<Alert.Root role="alert" data-testid="banner-file">
			<Alert.Title>coders/{file.name} cannot be used</Alert.Title>
			<Alert.Description>
				{file.detail ?? file.status}. Its last readable content stays in use, and it is read again
				every few seconds.
			</Alert.Description>
		</Alert.Root>
	{/each}
	{#each ahead as clock (clock.coder)}
		<Alert.Root>
			<Alert.Description>
				The clock of {name(clock.coder)}'s computer is about {clock.hours} hours ahead. Edits still
				combine correctly, but times shown may be off.
			</Alert.Description>
		</Alert.Root>
	{/each}
</div>
