<script lang="ts">
	import { untrack } from "svelte";
	// The workspace (SPEC §4): top bar, the unit area and the codebook panel side by side,
	// the bar for finding one's way below them, and the keyboard map of §4.6.
	import Banners from "$lib/components/Banners.svelte";
	import Settings from "$lib/components/Settings.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import * as Resizable from "$lib/components/ui/resizable";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import type { SaveStatus } from "$lib/session/saver";
	import CodebookPanel from "$lib/workspace/components/CodebookPanel.svelte";
	import CodePicker from "$lib/workspace/components/CodePicker.svelte";
	import ExportDialog from "$lib/workspace/components/ExportDialog.svelte";
	import NavigationBar from "$lib/workspace/components/NavigationBar.svelte";
	import Units from "$lib/workspace/components/Units.svelte";
	import { WorkspaceState } from "$lib/workspace/state.svelte";
	import Agreement from "./Agreement.svelte";
	import Codebooks from "./Codebooks.svelte";
	import Compare from "./Compare.svelte";
	import ProjectInfo from "./ProjectInfo.svelte";
	import Summary from "./Summary.svelte";

	let {
		app,
		created = false,
		onSwitch,
		onClose,
	}: {
		app: AppSession;
		/** The project was just made. */
		created?: boolean;
		onSwitch: () => void;
		onClose: () => void;
	} = $props();

	// Made once per open project: `App` makes this screen anew for another one.
	const ws = untrack(() => new WorkspaceState(app));
	type Panel = "compare" | "agreement" | "summary" | "codebooks" | "info";
	/** What takes the place of the unit area. */
	const panels: { id: Panel; label: string }[] = [
		{ id: "compare", label: "Compare" },
		{ id: "agreement", label: "Agreement" },
		{ id: "summary", label: "Summary" },
		{ id: "codebooks", label: "Codebooks" },
	];
	let shown = $state<"units" | Panel>("units");
	const toggleShown = (screen: Panel) => {
		shown = shown === screen ? "units" : screen;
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
		unsaved: "Unsaved changes",
		saving: "Saving…",
		not_saved: "Not saved",
	};

	$effect(() => {
		// Remember the place for the next time this project opens here.
		ws.remember();
	});

	/** The single unit `n` and `f` act on: the shown unit in focus, else the active one. */
	function current(): string | null {
		return ws.walk.layout === "focus"
			? (ws.walk.result.page?.units[0]?.id ?? null)
			: ws.walk.activeUnit;
	}

	function writeComment() {
		const unit = current();
		if (!unit) return;
		if (ws.walk.layout === "table") ws.commentUnit = unit;
		else document.getElementById(`comment-${unit}`)?.focus();
	}

	function toggleFlag() {
		const unit = current();
		const page = ws.walk.result.page?.units.find((u) => u.id === unit);
		if (!unit || !page) return;
		ws.run(() =>
			app.execute({ command: "set_discuss", unit, on: !page.discuss.includes(app.coderId) }),
		);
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
		const target = e.target instanceof HTMLElement ? e.target : null;
		// One can go on with the keys after ticking a unit.
		const typing =
			target?.closest("input:not([type='checkbox']), textarea, select, [contenteditable='true']") !=
			null;
		// Dialogs stay in the page while they animate closed; only open ones count.
		const dialogOpen =
			document.querySelector("[role='dialog'][data-state='open'], [role='alertdialog']") !== null;
		if (e.key === "Escape") {
			if (!dialogOpen && (target === searchBox || ws.walk.search)) {
				ws.walk.setSearch("");
				searchBox?.blur();
			}
			return;
		}
		if (typing || dialogOpen) return;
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
				ws.pickerOpen = true;
				break;
			case "0":
				ws.toggleNothing();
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

<svelte:window onkeydown={keydown} />

<div class="flex h-screen flex-col">
	<header class="flex flex-wrap items-center gap-2 border-b px-3 py-2">
		<h1 class="font-semibold" data-testid="project-name">{info.name}</h1>
		{#each panels as panel (panel.id)}
			<Button
				variant={shown === panel.id ? "secondary" : "ghost"}
				size="sm"
				onclick={() => toggleShown(panel.id)}
				aria-pressed={shown === panel.id}
				>{panel.label}</Button
			>
		{/each}
		<!-- As wide whatever it says: otherwise the bar wraps, and the page jumps, at some widths. -->
		<span
			class={[
				"ml-auto min-w-32 text-right text-sm",
				app.save.status === "not_saved" ? "font-medium text-destructive" : "text-muted-foreground",
			]}
			role="status"
			data-testid="save-status"
		>
			{STATUS[app.save.status]}
		</span>
		<span class="text-sm" data-testid="current-coder">{me?.name ?? app.coderId}</span>
		<Button variant="outline" size="sm" onclick={onSwitch}>Switch coder</Button>
		<Button variant="ghost" size="sm" onclick={() => (exporting = true)}>
			Export
			{#if app.undownloaded}
				<span
					class="size-2 rounded-full bg-amber-500"
					role="img"
					aria-label="(you have changes that are not downloaded)"
					title="You have changes that are not downloaded"
					data-testid="undownloaded"
				></span>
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
		<main class="mx-auto w-full max-w-5xl overflow-y-auto p-4"><ProjectInfo {app} {ws} /></main>
	{:else if shown === "compare"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3">
			<Compare {ws} onShowLeftOut={() => (shown = "info")} />
		</main>
	{:else if shown === "agreement"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3">
			<Agreement {ws} onShowLeftOut={() => (shown = "info")} />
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
					<div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3"><Units {ws} /></div>
				</main>
			</Resizable.Pane>
			<Resizable.Handle withHandle />
			<Resizable.Pane defaultSize={42} minSize={15}>
				<CodebookPanel {ws} onLeave={() => (editing = null)} />
			</Resizable.Pane>
		</Resizable.PaneGroup>
	{/if}
	{#if shown !== "info" && shown !== "codebooks"}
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
		<Dialog.Root
			open={true}
			onOpenChange={(shown) => {
				if (!shown) offering = false;
			}}
		>
			<Dialog.Content>
				<Dialog.Header>
					<Dialog.Title>Save the new project</Dialog.Title>
					<Dialog.Description>
						The project is only in this browser now. Download it as one .zip file, to keep a copy
						and to send it to your team. They open the file on their home screen.
					</Dialog.Description>
				</Dialog.Header>
				<div class="flex gap-2">
					<Button
						onclick={() => {
							app.download({ export: "bundle" });
							offering = false;
						}}
						>Download the project</Button
					>
					<Button variant="ghost" onclick={() => (offering = false)}>Later</Button>
				</div>
			</Dialog.Content>
		</Dialog.Root>
	{/if}
	{#if exporting}
		<ExportDialog {ws} onClose={() => (exporting = false)} />
	{/if}
</div>
