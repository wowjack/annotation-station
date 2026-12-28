<script lang="ts">
	// Screen switching (web/ARCHITECTURE.md §7) and the fatal stop (§5.4).
	import { onFatal } from "$lib/core";
	import { messageOf } from "$lib/errors";
	import { AppSession } from "$lib/session/app-session.svelte";
	import { type OpenedProject, openProject, type ToMerge } from "$lib/session/projects";
	import Fatal from "./screens/Fatal.svelte";
	import Home from "./screens/Home.svelte";
	import IdentityPicker from "./screens/IdentityPicker.svelte";
	import NewProject from "./screens/NewProject.svelte";
	import Workspace from "./screens/Workspace.svelte";

	type Screen =
		| { name: "home"; problem?: string }
		| { name: "new" }
		| { name: "identity"; project: OpenedProject; toMerge: ToMerge | null }
		| {
				name: "workspace";
				app: AppSession;
				created?: boolean;
				merging?: boolean;
				toMerge?: ToMerge | null;
		  };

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
		if (!(await leave(app))) return;
		current = { name: "identity", project: await openProject(projectId), toMerge: null };
	}

	/** Goes on in a project that was merged or put back, as whoever did that. */
	async function goOn(coder: string, project: OpenedProject) {
		const { coders } = project.session.query({ query: "project" });
		if (!coders.some((c) => c.id === coder)) {
			// They came to the project later than the state it was put back to.
			current = { name: "identity", project, toMerge: null };
			return;
		}
		try {
			const app = await AppSession.begin(project, { kind: "existing", coder });
			current = { name: "workspace", app, merging: true };
		} catch (e) {
			await project.close();
			current = { name: "home", problem: messageOf(e) };
		}
	}

	async function close(app: AppSession) {
		if (await leave(app)) current = { name: "home" };
	}
</script>

{#if fatal !== null}
	<Fatal message={fatal} />
{:else if current.name === "home"}
	<Home
		problem={current.problem}
		onOpened={(project, toMerge = null) => (current = { name: "identity", project, toMerge })}
		onNew={() => (current = { name: "new" })}
	/>
{:else if current.name === "new"}
	<NewProject
		onCreated={(app) => (current = { name: "workspace", app, created: true })}
		onCancel={() => (current = { name: "home" })}
	/>
{:else if current.name === "identity"}
	{@const { project, toMerge } = current}
	<IdentityPicker
		{project}
		toMerge={toMerge?.name}
		onChosen={(app) => (current = { name: "workspace", app, toMerge })}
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
			merging={current.merging}
			toMerge={current.toMerge}
			onSwitch={() => switchCoder(app)}
			onClose={() => close(app)}
			onReplaced={(project) => goOn(app.coderId, project)}
			onLost={(problem) => (current = { name: "home", problem })}
		/>
	{/key}
{/if}
