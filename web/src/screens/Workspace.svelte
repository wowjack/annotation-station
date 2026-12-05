<script lang="ts">
	// The workspace frame (SPEC §4): top bar, banners, and — until coding arrives in
	// milestone M4 — an overview of the project, or the project info.
	import Banners from "$lib/components/Banners.svelte";
	import { blockMessage, STATUS_LABEL } from "$lib/components/save-status";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import * as Table from "$lib/components/ui/table";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import ProjectInfo from "./ProjectInfo.svelte";

	let { app, onSwitch, onClose }: { app: AppSession; onSwitch: () => void; onClose: () => void } =
		$props();

	let showInfo = $state(false);
	const info = $derived(app.query({ query: "project" }));
	const me = $derived(info.coders.find((c) => c.id === app.coderId));
	const statusClass: Record<string, string> = {
		saved: "text-muted-foreground",
		saving: "text-muted-foreground",
		unsaved: "text-muted-foreground",
		not_saved: "text-destructive font-medium",
		blocked: "text-destructive font-medium",
	};
</script>

<div class="flex min-h-screen flex-col">
	<header class="flex flex-wrap items-center gap-3 border-b px-4 py-2">
		<span class="font-semibold" data-testid="project-name">{info.name}</span>
		<span
			class="ml-auto text-sm {statusClass[app.save.status]}"
			role="status"
			data-testid="save-status"
		>
			{STATUS_LABEL[app.save.status]}
		</span>
		<span class="text-sm" data-testid="current-coder">{me?.name ?? app.coderId}</span>
		<Button variant="outline" size="sm" onclick={onSwitch}>Switch coder</Button>
		<Button variant="ghost" size="sm" onclick={() => (showInfo = !showInfo)} aria-pressed={showInfo}
			>Project info</Button
		>
		<Button variant="ghost" size="sm" onclick={onClose}>Close project</Button>
	</header>

	<main class="mx-auto flex w-full max-w-5xl flex-col gap-4 p-4">
		<Banners {app} />
		{#if showInfo}
			<ProjectInfo {app} />
		{:else}
			<Card.Root>
				<Card.Header>
					<Card.Title><h1>{info.name}</h1></Card.Title>
					<Card.Description>{info.units} units · fields: {info.fields.join(", ")}</Card.Description>
				</Card.Header>
				<Card.Content>
					<Table.Root data-testid="coders">
						<Table.Header>
							<Table.Row
								><Table.Head>Coder</Table.Head><Table.Head>Units coded</Table.Head></Table.Row
							>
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
		{/if}
	</main>

	{#if app.save.status === "blocked" && !app.blockAcknowledged && app.save.blocked}
		<div class="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
			<div
				role="alertdialog"
				aria-modal="true"
				aria-labelledby="blocked-title"
				class="flex max-w-lg flex-col gap-3 rounded-xl bg-background p-6 shadow-lg"
			>
				<h2 id="blocked-title" class="text-lg font-semibold">Saving is blocked</h2>
				<p>{blockMessage(app.save.blocked, `${app.coderId}.json`)}</p>
				<p class="text-sm text-muted-foreground">
					If you continue, your changes stay in this tab only until the file can be read again.
				</p>
				<Button class="w-fit" onclick={() => (app.blockAcknowledged = true)}
					>Continue in this tab</Button
				>
			</div>
		</div>
	{/if}
</div>
