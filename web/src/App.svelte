<script lang="ts">
	// Screen switching (web/ARCHITECTURE.md §7) and the fatal stop (§5.4).
	import { tick } from "svelte";
	import { onFatal } from "$lib/core";
	import { messageOf } from "$lib/errors";
	import { AppSession } from "$lib/session/app-session.svelte";
	import { type OpenedProject, openProject, type ToMerge } from "$lib/session/projects";
	import type { Start } from "$lib/workspace/start";
	import Fatal from "./screens/Fatal.svelte";
	import Home from "./screens/Home.svelte";
	import IdentityPicker from "./screens/IdentityPicker.svelte";
	import NewProject from "./screens/NewProject.svelte";
	import Workspace from "./screens/Workspace.svelte";

	type Screen =
		| { name: "home"; problem?: string }
		/** Between two others, while a project is closed or opened. */
		| { name: "wait" }
		| { name: "new" }
		| { name: "identity"; project: OpenedProject; toMerge: ToMerge | null }
		| {
				name: "workspace";
				app: AppSession;
				created?: boolean;
				start?: Start;
				toMerge?: ToMerge | null;
		  };

	let current = $state.raw<Screen>({ name: "home" });
	let fatal = $state<string | null>(null);

	onFatal((e) => {
		if (current.name === "workspace") current.app.halt();
		// It mostly happens while Svelte works out what to show, when no state may change.
		queueMicrotask(() => (fatal = e.message));
	});

	/**
	 * Shows nothing of the project until the next screen is there: a session that is over cannot be
	 * asked anything. If there is no next screen, the home screen says why.
	 */
	async function goTo(next: () => Promise<Screen>) {
		current = { name: "wait" };
		// The screen before is gone then, and does nothing more.
		await tick();
		current = await next().catch((e) => ({ name: "home", problem: messageOf(e) }));
	}

	let leaving = false;
	/** Saves and closes, then goes on; asks before dropping changes that could not be saved. */
	async function leave(app: AppSession, next: () => Promise<Screen>) {
		if (leaving) return;
		leaving = true;
		try {
			await app.flush();
			if (app.unsaved && !confirm("Some changes are not saved yet. Leave anyway and lose them?"))
				return;
			await goTo(async () => {
				await app.close();
				return next();
			});
		} finally {
			leaving = false;
		}
	}

	const close = (app: AppSession) => leave(app, async () => ({ name: "home" }));
	const switchCoder = (app: AppSession) =>
		leave(app, async () => ({
			name: "identity",
			project: await openProject(app.project.projectId),
			toMerge: null,
		}));

	/** Goes on in another state of a project, as whoever put it in the place of the one before. */
	const goOn = (coder: string, project: OpenedProject, start: Start) =>
		goTo(async () => {
			try {
				const { coders } = project.session.query({ query: "project" });
				// They can have come to the project later than the state it was put back to.
				if (!coders.some((c) => c.id === coder))
					return { name: "identity", project, toMerge: null };
				const app = await AppSession.begin(project, { kind: "existing", coder });
				return { name: "workspace", app, start };
			} catch (e) {
				await project.close();
				throw e;
			}
		});
</script>

{#if fatal !== null}
	<Fatal message={fatal} />
{:else if current.name === "home"}
	<Home
		problem={current.problem}
		onOpened={(project, toMerge = null) => (current = { name: "identity", project, toMerge })}
		onNew={() => (current = { name: "new" })}
	/>
{:else if current.name === "wait"}
	<p class="p-8 text-muted-foreground" role="status">One moment…</p>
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
			start={current.start}
			toMerge={current.toMerge}
			onSwitch={() => switchCoder(app)}
			onClose={() => close(app)}
			onReplaced={(project, start) => goOn(app.coderId, project, start)}
			onLost={(problem) => (current = { name: "home", problem })}
		/>
	{/key}
{/if}
