<script lang="ts">
	// "Who are you?" — every time a project opens (SPEC §3.2). The coder last used in this
	// browser is preselected but never resumed silently: a machine may be shared.
	import { untrack } from "svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Identity } from "$lib/core/types/Identity";
	import { messageOf } from "$lib/errors";
	import { goOnHere } from "$lib/keys";
	import { AppSession } from "$lib/session/app-session.svelte";
	import { rememberedIdentity } from "$lib/session/identity";
	import type { OpenedProject } from "$lib/session/projects";

	let {
		project,
		toMerge,
		onChosen,
		onCancel,
	}: {
		project: OpenedProject;
		/** The name of the file that it was opened with, which will be merged into it. */
		toMerge?: string;
		onChosen: (app: AppSession) => void;
		onCancel: () => void;
	} = $props();

	// A coder whose codes are a column of the data has no file to write to.
	const coders = $derived(
		project.session.query({ query: "project" }).coders.filter((c) => c.column === null),
	);
	// The preselection is taken once, when the picker opens. Where nobody has used the project yet
	// there is none: it came from somebody else, who would be the wrong one.
	let choice = $state<string | null>(
		untrack(() => {
			const remembered = rememberedIdentity(project.projectId);
			return coders.find((c) => c.id === remembered)?.id ?? (coders.length > 0 ? null : "new");
		}),
	);
	let newName = $state("");
	const key = (name: string) => name.trim().toLowerCase();
	/** Who has the name that I am about to add. */
	const namesake = $derived(
		choice === "new" ? coders.find((c) => key(c.name) === key(newName)) : undefined,
	);
	let error = $state<string | null>(null);
	let busy = $state(false);
	const ready = $derived(!busy && choice !== null && (choice !== "new" || newName.trim() !== ""));

	async function go() {
		if (!ready || choice === null) return;
		error = null;
		const who: Identity =
			choice === "new"
				? { kind: "new", name: newName.trim() }
				: { kind: "existing", coder: choice };
		busy = true;
		try {
			onChosen(await AppSession.begin(project, who));
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}
</script>

<main class="mx-auto flex max-w-xl flex-col gap-6 p-8">
	<Card.Root>
		<Card.Header>
			<Card.Title><h1 {@attach goOnHere}>Who are you?</h1></Card.Title>
			<Card.Description>{project.name}</Card.Description>
		</Card.Header>
		<Card.Content>
			<form
				class="flex flex-col gap-4"
				onsubmit={(e) => {
					e.preventDefault();
					void go();
				}}
			>
				{#if toMerge}
					<Alert.Root data-testid="will-merge">
						<Alert.Description>
							You already have this project in this browser. Next you see what is new in {toMerge},
							and decide what to take into your copy.
						</Alert.Description>
					</Alert.Root>
				{/if}
				<fieldset class="flex flex-col gap-2" aria-label="Coder">
					{#each coders as coder (coder.id)}
						<label class="flex items-center gap-3">
							<input type="radio" name="coder" value={coder.id} bind:group={choice}>
							<span
								>{coder.name} <span class="text-xs text-muted-foreground">({coder.id})</span></span
							>
						</label>
					{/each}
					<label class="flex items-center gap-3">
						<input type="radio" name="coder" value="new" bind:group={choice}>
						<span>I'm new to this project</span>
					</label>
				</fieldset>
				{#if choice === "new"}
					<div class="flex flex-col gap-1.5">
						<Label for="new-coder-name">Your name</Label>
						<Input id="new-coder-name" bind:value={newName} maxlength={80} />
						<div role="status">
							{#if namesake}
								<p class="text-sm text-warning" data-testid="namesake">
									This project has a coder called {namesake.name} already. If that is you, choose
									the name above. Otherwise your work would be kept as that of two people.
								</p>
							{/if}
						</div>
					</div>
				{/if}
				{#if error}
					<Alert.Root variant="destructive" role="alert"
						><Alert.Description>{error}</Alert.Description></Alert.Root
					>
				{/if}
				<div class="flex gap-3">
					<Button type="submit" disabled={!ready}>Continue</Button>
					<Button type="button" variant="ghost" onclick={onCancel}>Cancel</Button>
				</div>
			</form>
		</Card.Content>
	</Card.Root>
</main>
