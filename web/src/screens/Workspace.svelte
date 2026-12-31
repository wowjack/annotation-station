<script lang="ts">
	// The workspace (SPEC §4): top bar, the unit area and the codebook panel side by side,
	// the bar for finding one's way below them, and the keyboard map of §4.6.
	import { onMount, tick, untrack } from "svelte";
	import Ask from "$lib/components/Ask.svelte";
	import Banners from "$lib/components/Banners.svelte";
	import Settings from "$lib/components/Settings.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Resizable from "$lib/components/ui/resizable";
	import { messageOf } from "$lib/errors";
	import { dialogOpen, isForField } from "$lib/keys";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import type { OpenedProject, ToMerge } from "$lib/session/projects";
	import type { SaveStatus } from "$lib/session/saver";
	import { commentBox } from "$lib/workspace/comments";
	import CodebookPanel from "$lib/workspace/components/CodebookPanel.svelte";
	import CodePicker from "$lib/workspace/components/CodePicker.svelte";
	import ExportDialog from "$lib/workspace/components/ExportDialog.svelte";
	import NavigationBar from "$lib/workspace/components/NavigationBar.svelte";
	import Units from "$lib/workspace/components/Units.svelte";
	import type { Panel, Replaced, Start } from "$lib/workspace/start";
	import { WorkspaceState } from "$lib/workspace/state.svelte";
	import Agreement from "./Agreement.svelte";
	import Codebooks from "./Codebooks.svelte";
	import Compare from "./Compare.svelte";
	import Merge from "./Merge.svelte";
	import ProjectInfo from "./ProjectInfo.svelte";
	import Summary from "./Summary.svelte";

	let {
		app,
		created = false,
		start = null,
		toMerge = null,
		onSwitch,
		onClose,
		onReplaced,
		onLost,
	}: {
		app: AppSession;
		/** The project was just made. */
		created?: boolean;
		/** Goes on from another workspace. */
		start?: Start | null;
		/** A project file to merge right away. */
		toMerge?: ToMerge | null;
		onSwitch: () => void;
		onClose: () => void;
		/** Another state of the project came in its place. This session is over; it goes on there. */
		onReplaced: (project: OpenedProject, start: Start) => void;
		/** The same, but the project has to be opened again. */
		onLost: (why: string) => void;
	} = $props();

	// Made once per open project: `App` makes this screen anew for another one.
	const ws = untrack(() => new WorkspaceState(app, start?.unit));
	const panels: { id: Panel; label: string }[] = [
		{ id: "merge", label: "Merge" },
		{ id: "compare", label: "Compare" },
		{ id: "agreement", label: "Agreement" },
		{ id: "summary", label: "Summary" },
		{ id: "codebooks", label: "Codebooks" },
	];
	let shown = $state(untrack(() => start?.shown ?? (toMerge ? "merge" : "units")));
	/** What Compare starts with: what the last merge brought in, or the current unit. */
	let comparing = $state<"merged" | "current" | null>(null);
	const toggleShown = (screen: Panel) => {
		shown = shown === screen ? "units" : screen;
		comparing = null;
		// Choosing among the codebooks ends changing one that is not mine.
		if (screen === "codebooks") editing = null;
	};
	/** A codebook other than mine that the panel shows for changing it (SPEC §5.7). */
	let editing = $state<string | null>(null);
	/** These screens count with a codebook of one's choice; elsewhere it is the one edited. */
	const counting: (typeof shown)[] = ["compare", "agreement", "summary"];
	$effect(() => {
		const book = editing;
		if (!counting.includes(shown)) untrack(() => app.view(book));
	});
	let exporting = $state(false);
	/** A new project is only in this browser: it has to be downloaded to be shared. */
	let offering = $state(untrack(() => created));
	let searchBox = $state<HTMLInputElement | null>(null);

	const info = $derived(app.query({ query: "project" }));
	const me = $derived(info.coders.find((c) => c.id === app.coderId));
	const STATUS: Record<SaveStatus, string> = {
		saved: "Saved",
		// Saving begins right away.
		unsaved: "Saving…",
		saving: "Saving…",
		not_saved: "Not saved",
	};

	$effect(() => {
		// Remember the place for the next time this project opens here.
		ws.remember();
	});

	onMount(() => {
		if (toMerge) void ws.merge.choose(toMerge);
		return () => ws.merge.end();
	});

	/** A file is dragged over the window. */
	let dropping = $state(false);

	/** Takes up a project file, to go through what is new in it (SPEC §3.9). */
	function takeUp(files: File[]) {
		const [file, ...more] = files;
		if (!file || ws.merge.busy !== null) return;
		shown = "merge";
		if (more.length > 0) ws.merge.error = "Merge one project file at a time.";
		else void ws.merge.choose(file);
	}

	/** Otherwise the browser would leave the app and show the file. */
	function dragged(e: DragEvent): File[] | null {
		if (!e.dataTransfer?.types.includes("Files")) return null;
		e.preventDefault();
		return [...e.dataTransfer.files];
	}

	/** Runs what puts other files in the place of the project's, and goes on in what comes out. */
	async function replace(work: () => Promise<Replaced | null>) {
		const unit = ws.walk.shownUnit?.id ?? null;
		try {
			const replaced = await work();
			if (replaced) onReplaced(replaced.project, { shown, unit, added: replaced.added ?? null });
		} catch (e) {
			onLost(messageOf(e));
		}
	}

	/** The single unit `n` and `f` act on: the shown unit in focus, else the active one. */
	function current(): string | null {
		return ws.walk.layout === "focus"
			? (ws.walk.result.page?.units[0]?.id ?? null)
			: ws.walk.activeUnit;
	}

	/** Shows everybody's work on a unit. */
	function compare(unit: string) {
		ws.commentUnit = null;
		ws.walk.activeUnit = unit;
		comparing = "current";
		shown = "compare";
	}

	async function showLeftOut() {
		shown = "info";
		await tick();
		const list = document.getElementById("left-out");
		list?.scrollIntoView();
		list?.focus({ preventScroll: true });
	}

	function writeComment() {
		const unit = current();
		if (!unit) return;
		if (ws.walk.layout === "table") ws.commentUnit = unit;
		else document.getElementById(commentBox({ kind: "unit", unit }))?.focus();
	}

	function toggleFlag() {
		const unit = current();
		const page = ws.walk.result.page?.units.find((u) => u.id === unit);
		if (!unit || !page) return;
		ws.execute({ command: "set_flag", unit, on: !page.flagged_by.includes(app.coderId) });
	}

	/** The next or previous group: the innermost with [ ], the outermost with { }. */
	function goOn(key: string) {
		const innermost = ws.walk.groupFields.length - 1;
		if (innermost < 0) return;
		const level = key === "{" || key === "}" ? 0 : innermost;
		const at = ws.walk.place?.levels[level];
		const step = key === "]" || key === "}" ? at?.next : at?.prev;
		if (step) ws.walk.go(level, step);
	}

	function keydown(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey || shown !== "units") return;
		// Something else has used the key already, or what it would act on is being replaced.
		if (e.defaultPrevented || ws.merge.busy !== null) return;
		if (e.key === "Escape") {
			if (!dialogOpen() && (e.target === searchBox || ws.walk.search)) {
				ws.walk.setSearch("");
				searchBox?.blur();
			}
			return;
		}
		if (dialogOpen() || isForField(e)) return;
		const focus = ws.walk.layout === "focus";
		switch (e.key) {
			case "ArrowRight":
			case "j":
				ws.walk.turn(1);
				break;
			case "ArrowLeft":
			case "k":
				ws.walk.turn(-1);
				break;
			case "ArrowDown":
				if (focus) return;
				ws.walk.moveActive(1);
				break;
			case "ArrowUp":
				if (focus) return;
				ws.walk.moveActive(-1);
				break;
			case "]":
			case "[":
			case "}":
			case "{":
				goOn(e.key);
				break;
			case "u":
				ws.walk.goToUncoded();
				break;
			case "x":
				if (focus || !ws.walk.activeUnit) return;
				ws.toggleSelected(ws.walk.activeUnit, false);
				break;
			case "c":
				if (!ws.codebook.mine) return;
				ws.pickerOpen = true;
				break;
			case "d":
				if (!ws.setup.show.some((shown) => shown.renderer === "diff-prev")) return;
				ws.fullCode = !ws.fullCode;
				break;
			case "0":
				if (!ws.codebook.mine) return;
				ws.toggleNothing();
				break;
			case "s":
				if (!ws.codebook.mine) return;
				ws.sayRight(ws.target());
				break;
			case "n":
				writeComment();
				break;
			case "f":
				toggleFlag();
				break;
			case "/":
				searchBox?.focus();
				break;
			default:
				return;
		}
		e.preventDefault();
	}
</script>

<svelte:window
	onkeydown={keydown}
	ondragover={(e) => (dropping = dragged(e) !== null)}
	ondragleave={(e) => {
		if (e.relatedTarget === null) dropping = false;
	}}
	ondrop={(e) => {
		dropping = false;
		takeUp(dragged(e) ?? []);
	}}
/>

{#snippet dot(testid: string, label: string, title: string)}
	<span
		class="size-2 rounded-full bg-attention"
		role="img"
		aria-label={`(${label})`}
		{title}
		data-testid={testid}
	></span>
{/snippet}

{#if ws.merge.busy || dropping}
	<div class="fixed inset-0 z-50 grid place-items-center bg-background/80">
		<p class="rounded-lg border bg-popover px-4 py-3" role="status">
			{ws.merge.busy ?? "Drop a project file to merge it"}
		</p>
	</div>
{/if}

<!-- In a low window, such as at 200% zoom, the page scrolls, so that the bars leave room for the rest. -->
<div class="flex h-screen min-h-112 flex-col" inert={ws.merge.busy !== null}>
	<!-- Its two halves stay on one line each when they do not fit beside each other. -->
	<header class="flex flex-wrap items-center gap-x-1.5 gap-y-2 border-b px-3 py-2">
		<div class="flex flex-wrap items-center gap-1.5">
			<h1 class="font-semibold" data-testid="project-name">{info.name}</h1>
			{#each panels as panel (panel.id)}
				<Button
					variant={shown === panel.id ? "secondary" : "ghost"}
					size="sm"
					onclick={() => toggleShown(panel.id)}
					aria-pressed={shown === panel.id}
				>
					{panel.label}
					{#if panel.id === "merge" && ws.merge.unfinished}
						{@render dot("merge-unfinished", "not finished", "You have not finished a merge")}
					{/if}
				</Button>
			{/each}
		</div>
		<div class="ml-auto flex flex-wrap items-center justify-end gap-1.5">
			<!-- As wide whatever it says: otherwise the bar wraps, and the page jumps, at some widths. -->
			<span
				class={[
					"min-w-20 text-right text-sm",
					app.save.status === "not_saved"
						? "font-medium text-destructive"
						: "text-muted-foreground",
				]}
				role="status"
				data-testid="save-status"
			>
				{STATUS[app.save.status]}
			</span>
			<span class="text-sm" data-testid="current-coder">{me?.name ?? app.coderId}</span>
			<Button
				variant="outline"
				size="sm"
				aria-label="Switch coder"
				title="Let another coder go on in this browser"
				onclick={onSwitch}
				>Switch</Button
			>
			<Button variant="ghost" size="sm" onclick={() => (exporting = true)}>
				Export
				{#if app.undownloaded}
					{@render dot(
						"undownloaded",
						"you have changes that are not downloaded",
						"You have changes that are not downloaded",
					)}
				{/if}
			</Button>
			<Button
				variant={shown === "info" ? "secondary" : "ghost"}
				size="sm"
				onclick={() => toggleShown("info")}
				aria-pressed={shown === "info"}
				>Project info</Button
			>
			<Button variant="ghost" size="sm" onclick={onClose}>Close project</Button>
			<Settings />
		</div>
	</header>

	<div class="flex flex-col gap-2 px-3 pt-2 empty:hidden">
		<Banners {app} />
		{#if ws.error}
			<Alert.Root variant="destructive" role="alert" data-testid="command-error">
				<Alert.Description class="flex items-center gap-2">
					{ws.error}
					<Button variant="ghost" size="xs" onclick={() => (ws.error = null)}>Dismiss</Button>
				</Alert.Description>
			</Alert.Root>
		{/if}
	</div>

	{#if shown === "info"}
		<main class="mx-auto w-full max-w-5xl overflow-y-auto p-4">
			<ProjectInfo {app} {ws} added={start?.added} onReplaced={replace} />
		</main>
	{:else if shown === "merge"}
		<main class="min-h-0 flex-1 overflow-y-auto">
			<Merge
				{ws}
				onFiles={takeUp}
				onReplaced={replace}
				onLater={() => (shown = "units")}
				onGoThrough={() => {
					comparing = "merged";
					shown = "compare";
				}}
				onRecheck={() => {
					ws.goThroughRecheck();
					shown = "units";
				}}
			/>
		</main>
	{:else if shown === "compare"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3">
			<Compare {ws} about={comparing} onShowLeftOut={showLeftOut} />
		</main>
	{:else if shown === "agreement"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3">
			<Agreement {ws} onShowLeftOut={showLeftOut} />
		</main>
	{:else if shown === "summary"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3"><Summary {ws} fields={info.fields} /></main>
	{:else if shown === "codebooks"}
		<main class="mx-auto w-full max-w-5xl overflow-y-auto p-4">
			<Codebooks
				{ws}
				onEdit={(id) => {
					editing = id === info.my_codebook ? null : id;
					shown = "units";
				}}
			/>
		</main>
	{:else}
		<Resizable.PaneGroup
			direction="horizontal"
			class="min-h-0 flex-1"
			autoSaveId="annotation-station-workspace"
		>
			<Resizable.Pane defaultSize={58} minSize={30}>
				<main class="flex h-full flex-col" aria-label="Units">
					<div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
						<Units {ws} onCompare={compare} />
					</div>
				</main>
			</Resizable.Pane>
			<Resizable.Handle withHandle title="Width of the units and the codebook" />
			<Resizable.Pane defaultSize={42} minSize={15}>
				<CodebookPanel {ws} onLeave={() => (editing = null)} />
			</Resizable.Pane>
		</Resizable.PaneGroup>
	{/if}
	{#if !["info", "codebooks", "merge"].includes(shown)}
		<NavigationBar {ws} walking={shown === "units"} bind:searchBox />
	{/if}

	<CodePicker
		{ws}
		bind:open={ws.pickerOpen}
		description={ws.target().length === 1
			? "For the current unit."
			: `For ${ws.target().length} selected units.`}
		states={ws.codeStates()}
		nothing={ws.nothing()}
		onToggle={(code) => ws.toggleCode(code)}
		onNothing={() => ws.toggleNothing()}
	/>
	{#if offering}
		<Ask
			title="Save the new project"
			yes="Download the project"
			no="Later"
			onYes={() => {
				app.downloadProject();
				offering = false;
			}}
			onClose={() => (offering = false)}
		>
			{#snippet about()}
				The project is only in this browser now. Download it as one .zip file, to keep a copy and to
				send it to your team. They open the file on their home screen.
			{/snippet}
		</Ask>
	{/if}
	{#if exporting}
		<ExportDialog {ws} onClose={() => (exporting = false)} />
	{/if}
</div>
