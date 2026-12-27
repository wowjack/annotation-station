<script lang="ts">
	// "Who are you?" — every time a project opens (SPEC §3.2). The coder last used in this
	// browser is preselected but never resumed silently: a machine may be shared.
	import { untrack } from "svelte";
	import ConversionNotice from "$lib/components/ConversionNotice.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Card from "$lib/components/ui/card";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Identity } from "$lib/core/types/Identity";
	import { messageOf } from "$lib/errors";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { begin } from "$lib/session/begin";
	import { mustTell, told } from "$lib/session/conversion";
	import { rememberedIdentity } from "$lib/session/identity";
	import type { OpenedProject } from "$lib/session/project";

	let {
		project,
		onChosen,
		onCancel,
	}: { project: OpenedProject; onChosen: (app: AppSession) => void; onCancel: () => void } =
		$props();

	// A coder whose codes are a column of the data has no file to write to.
	const coders = $derived(
		project.session.query({ query: "project" }).coders.filter((c) => c.column === null),
	);
	// The preselection is taken once, when the picker opens.
	let choice = $state<string>(
		untrack(() => {
			const remembered = rememberedIdentity(project.projectId);
			return coders.find((c) => c.id === remembered)?.id ?? coders[0]?.id ?? "new";
		}),
	);
	// A project from an earlier major version is explained before anyone works in it.
	let telling = $state(untrack(() => mustTell(project.projectId, project.conversion)));
	let newName = $state("");
	let error = $state<string | null>(null);
	let busy = $state(false);

	async function go() {
		error = null;
		const who: Identity =
			choice === "new"
				? { kind: "new", name: newName.trim() }
				: { kind: "existing", coder: choice };
		busy = true;
		try {
			const app = await begin(project, who);
			if (app === null) {
				const name = coders.find((c) => c.id === choice)?.name ?? choice;
				error = `This project is already open as ${name} in another tab of this browser. Switch to that tab, or close it first.`;
				return;
			}
			onChosen(app);
		} catch (e) {
			error = messageOf(e);
		} finally {
			busy = false;
		}
	}
</script>

<main class="mx-auto flex max-w-xl flex-col gap-6 p-8">
	{#if telling && project.conversion}
		{@const conversion = project.conversion}
		<ConversionNotice
			name={project.name}
			{conversion}
			onContinue={() => {
				told(project.projectId, conversion);
				telling = false;
			}}
			{onCancel}
		/>
	{:else}
		<Card.Root>
			<Card.Header>
				<Card.Title><h1>Who are you?</h1></Card.Title>
				<Card.Description>{project.name}</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-4">
				{#if project.skipped?.length}
					<Alert.Root variant="destructive" role="alert" data-testid="skipped">
						<Alert.Title>Some files could not be brought in</Alert.Title>
						<Alert.Description>
							<ul>
								{#each project.skipped as file (file.name)}
									<li>{file.name}: {file.why}</li>
								{/each}
							</ul>
							If one of them is yours, restore it first (for example from the drive's version
							history) and open the project again.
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
					</div>
				{/if}
				{#if error}
					<Alert.Root variant="destructive" role="alert"
						><Alert.Description>{error}</Alert.Description></Alert.Root
					>
				{/if}
				<div class="flex gap-3">
					<Button onclick={go} disabled={busy || (choice === "new" && newName.trim() === "")}
						>Continue</Button
					>
					<Button variant="ghost" onclick={onCancel}>Cancel</Button>
				</div>
			</Card.Content>
		</Card.Root>
	{/if}
</main>
