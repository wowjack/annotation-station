<script lang="ts">
	// Open a project file, start a new project, or go on with one (SPEC §3.1,
	// web/ARCHITECTURE.md §7).
	import Settings from "$lib/components/Settings.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import { coreVersion } from "$lib/core";
	import { messageOf } from "$lib/errors";
	import { goOnHere } from "$lib/keys";
	import { importProject, type OpenedProject, type ToMerge } from "$lib/session/projects";
	import { canKeepProjects } from "$lib/storage/capabilities";
	import BrowserProjects from "./BrowserProjects.svelte";

	let {
		problem,
		onOpened,
		onNew,
	}: {
		/** Why the project that was open is not any more. */
		problem?: string;
		/** `toMerge` is the file it was opened with, if the project was in this browser already. */
		onOpened: (project: OpenedProject, toMerge?: ToMerge | null) => void;
		onNew: () => void;
	} = $props();

	/** Whether the browser can keep projects; `null` until it has said so. */
	let keeps = $state<boolean | null>(null);
	let error = $state<string | null>(null);
	/** How many things are being done. */
	let doing = $state(0);
	const busy = $derived(doing > 0);
	let fileInput = $state<HTMLInputElement | null>(null);

	$effect(() => {
		void canKeepProjects().then((able) => (keeps = able));
	});

	/** Once somebody does something, why they are here is no news any more. */
	let news = $state(true);
	const wrong = $derived(error ?? (news ? problem : null));

	/** Runs an action, by itself or because somebody `asked` for it, and shows what goes wrong. */
	async function attempt(action: () => Promise<void>, asked = true) {
		if (asked) {
			error = null;
			news = false;
		}
		doing += 1;
		try {
			await action();
		} catch (e) {
			error = messageOf(e);
		} finally {
			doing -= 1;
		}
	}

	/** Brings in the chosen file, and clears the input so that the same choice works again. */
	function bringIn(input: HTMLInputElement) {
		const file = input.files?.[0];
		input.value = "";
		if (!file) return;
		void attempt(async () => {
			const { project, merge } = await importProject(file);
			onOpened(project, merge);
		});
	}
</script>

<main class="mx-auto flex min-h-screen max-w-3xl flex-col gap-6 p-8">
	<header class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold" {@attach goOnHere}>Annotation Station</h1>
		<p class="text-muted-foreground">Hopefully useful data annotation tool.</p>
	</header>

	{#if keeps === false}
		<Alert.Root>
			<Alert.Title>This browser cannot keep projects</Alert.Title>
			<Alert.Description>
				Use a current version of Chrome, Edge, Firefox or Safari (26 or newer), outside a private
				window.
			</Alert.Description>
		</Alert.Root>
	{:else if keeps}
		<div class="flex flex-col gap-2">
			<div class="flex flex-wrap gap-3">
				<Button onclick={() => fileInput?.click()} disabled={busy}>Open project (.zip)</Button>
				<Button variant="outline" onclick={onNew} disabled={busy}>New project</Button>
			</div>
			<p class="text-sm text-muted-foreground">
				A project travels as one .zip file. Everything is static, no data leaves your machine.
			</p>
			<input
				bind:this={fileInput}
				id="project-file"
				type="file"
				accept=".zip,application/zip"
				class="hidden"
				aria-label="Project file"
				onchange={(e) => bringIn(e.currentTarget)}
			>
		</div>
	{/if}

	{#if wrong}
		<Alert.Root variant="destructive" role="alert">
			<Alert.Title>That did not work</Alert.Title>
			<Alert.Description>{wrong}</Alert.Description>
		</Alert.Root>
	{/if}

	{#if keeps}
		<BrowserProjects {attempt} {busy} {onOpened} />
	{/if}

	<footer class="mt-auto flex items-center gap-2 text-sm text-muted-foreground">
		Version <Badge variant="secondary" data-testid="core-version">{coreVersion()}</Badge>
		<span class="ml-auto"><Settings /></span>
	</footer>
</main>
