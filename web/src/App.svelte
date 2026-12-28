<script lang="ts">
	// Screen switching (web/ARCHITECTURE.md §7) and the fatal stop (§5.4).
	import { onFatal } from "$lib/core";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import { type OpenedProject, openProject } from "$lib/session/projects";
	import Fatal from "./screens/Fatal.svelte";
	import Home from "./screens/Home.svelte";
	import IdentityPicker from "./screens/IdentityPicker.svelte";
	import NewProject from "./screens/NewProject.svelte";
	import Workspace from "./screens/Workspace.svelte";

	type Screen =
		| { name: "home" }
		| { name: "new" }
		| { name: "identity"; project: OpenedProject }
		| { name: "workspace"; app: AppSession; created?: boolean };

	let current = $state.raw<Screen>({ name: "home" });
	let fatal = $state<string | null>(null);

	onFatal((e) => {
		if (current.name === "workspace") current.app.halt();
		fatal = e.message;
	});

	/** Saves and closes; asks before dropping changes that could not be saved. */
	async function leave(app: AppSession): Promise<boolean> {
		await app.flush();
		if (app.save.status !== "saved") {
			if (!confirm("Some changes are not saved yet. Leave anyway and lose them?")) return false;
		}
		await app.close();
		return true;
	}

	async function switchCoder(app: AppSession) {
		const { projectId } = app.project;
		if (await leave(app)) current = { name: "identity", project: await openProject(projectId) };
	}

	async function close(app: AppSession) {
		if (await leave(app)) current = { name: "home" };
	}
</script>

{#if fatal !== null}
	<Fatal message={fatal} />
{:else if current.name === "home"}
	<Home
		onOpened={(project) => (current = { name: "identity", project })}
		onNew={() => (current = { name: "new" })}
	/>
{:else if current.name === "new"}
	<NewProject
		onCreated={(app) => (current = { name: "workspace", app, created: true })}
		onCancel={() => (current = { name: "home" })}
	/>
{:else if current.name === "identity"}
	{@const project = current.project}
	<IdentityPicker
		{project}
		onChosen={(app) => (current = { name: "workspace", app })}
		onCancel={async () => {
			await project.close();
			current = { name: "home" };
		}}
	/>
{:else}
	{@const app = current.app}
	{#key app}
		<Workspace
			{app}
			created={current.created}
			onSwitch={() => switchCoder(app)}
			onClose={() => close(app)}
		/>
	{/key}
{/if}
