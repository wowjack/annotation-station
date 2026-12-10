<script lang="ts">
	import { untrack } from "svelte";
	// The workspace (SPEC §4): top bar, the unit area and the codebook panel side by side,
	// and the keyboard map of §4.6.
	import Banners from "$lib/components/Banners.svelte";
	import { blockMessage, STATUS_LABEL } from "$lib/components/save-status";
	import * as Alert from "$lib/components/ui/alert";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import * as Resizable from "$lib/components/ui/resizable";
	import type { AppSession } from "$lib/session/app-session.svelte";
	import CodebookPanel from "$lib/workspace/components/CodebookPanel.svelte";
	import CodePicker from "$lib/workspace/components/CodePicker.svelte";
	import ExportDialog from "$lib/workspace/components/ExportDialog.svelte";
	import Units from "$lib/workspace/components/Units.svelte";
	import ViewEditor from "$lib/workspace/components/ViewEditor.svelte";
	import { WorkspaceState } from "$lib/workspace/state.svelte";
	import Agreement from "./Agreement.svelte";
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

	// The workspace state lives as long as this screen, which is created per session.
	const ws = $derived(new WorkspaceState(app));
	type Panel = "compare" | "agreement" | "summary" | "info";
	/** What takes the place of the unit area. */
	const panels: { id: Panel; label: string }[] = [
		{ id: "compare", label: "Compare" },
		{ id: "agreement", label: "Agreement" },
		{ id: "summary", label: "Summary" },
	];
	let shown = $state<"units" | Panel>("units");
	const toggleShown = (screen: Panel) => {
		shown = shown === screen ? "units" : screen;
	};
	let editor = $state<{ kind: "edit"; id: string | null } | { kind: "new" } | null>(null);
	let exporting = $state(false);
	/** A new project that is only in this browser has to be downloaded to be shared. */
	let offering = $state(untrack(() => created && app.private));
	let searchBox = $state<HTMLInputElement | null>(null);
	let searchText = $state("");
	let searchTimer: ReturnType<typeof setTimeout> | undefined;

	const info = $derived(app.query({ query: "project" }));
	const me = $derived(info.coders.find((c) => c.id === app.coderId));
	const statusClass: Record<string, string> = {
		saved: "text-muted-foreground",
		saving: "text-muted-foreground",
		unsaved: "text-muted-foreground",
		not_saved: "text-destructive font-medium",
		blocked: "text-destructive font-medium",
	};

	$effect(() => {
		// Remember the view and position for the next time this project opens here.
		void [ws.viewId, ws.activeUnit, ws.page];
		ws.remember();
	});

	function search(text: string) {
		searchText = text;
		clearTimeout(searchTimer);
		searchTimer = setTimeout(() => ws.setSearch(text), 200);
	}

	/** The single unit `n` and `d` act on: the shown unit in focus, else the active one. */
	function current(): string | null {
		return ws.view.layout === "focus" ? (ws.result.page?.units[0]?.id ?? null) : ws.activeUnit;
	}

	function editNote() {
		const unit = current();
		if (!unit) return;
		if (ws.view.layout === "table") ws.noteUnit = unit;
		else document.getElementById(`note-${unit}`)?.focus();
	}

	function toggleDiscuss() {
		const unit = current();
		const page = ws.result.page?.units.find((u) => u.id === unit);
		if (!unit || !page) return;
		ws.run(() =>
			app.execute({ command: "set_discuss", unit, on: !page.discuss.includes(app.coderId) }),
		);
	}

	function keydown(e: KeyboardEvent) {
		if (e.ctrlKey || e.metaKey || e.altKey || shown !== "units") return;
		const target = e.target instanceof HTMLElement ? e.target : null;
		const typing = target?.closest("input, textarea, select, [contenteditable='true']") != null;
		// Dialogs stay in the page while they animate closed; only open ones count.
		const dialogOpen =
			document.querySelector("[role='dialog'][data-state='open'], [role='alertdialog']") !== null;
		if (e.key === "Escape") {
			if (!dialogOpen && (target === searchBox || ws.search)) {
				search("");
				ws.setSearch("");
				searchBox?.blur();
			}
			return;
		}
		if (typing || dialogOpen) return;
		const focus = ws.view.layout === "focus";
		switch (e.key) {
			case "ArrowRight":
			case "j":
				ws.turn(1);
				break;
			case "ArrowLeft":
			case "k":
				ws.turn(-1);
				break;
			case "ArrowDown":
				if (focus) return;
				ws.moveActive(1);
				break;
			case "ArrowUp":
				if (focus) return;
				ws.moveActive(-1);
				break;
			case "x":
				if (focus || !ws.activeUnit) return;
				ws.toggleSelected(ws.activeUnit, false);
				break;
			case "c":
				ws.pickerOpen = true;
				break;
			case "n":
				editNote();
				break;
			case "d":
				toggleDiscuss();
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
		<span class="font-semibold" data-testid="project-name">{info.name}</span>
		<select
			class="h-8 rounded-lg border border-input bg-transparent px-2 text-sm"
			aria-label="View"
			value={ws.viewId ?? ""}
			onchange={(e) => ws.selectView(e.currentTarget.value || null)}
		>
			{#each ws.views.views as v (v.id)}
				<option value={v.id}>{v.def.name}</option>
			{/each}
			{#if ws.views.views.length === 0}
				<option value="">{ws.views.default_view.name} (not saved)</option>
			{/if}
		</select>
		<Button variant="ghost" size="sm" onclick={() => (editor = { kind: "edit", id: ws.viewId })}
			>Edit view</Button
		>
		<Button variant="ghost" size="sm" onclick={() => (editor = { kind: "new" })}>New view</Button>
		{#each panels as panel (panel.id)}
			<Button
				variant={shown === panel.id ? "secondary" : "ghost"}
				size="sm"
				onclick={() => toggleShown(panel.id)}
				aria-pressed={shown === panel.id}
				>{panel.label}</Button
			>
		{/each}
		<Input
			bind:ref={searchBox}
			type="search"
			class="h-8 w-48"
			placeholder="Search (/)"
			aria-label="Search"
			value={searchText}
			oninput={(e) => search(e.currentTarget.value)}
		/>
		{#if ws.search}
			<span class="text-xs text-muted-foreground" data-testid="match-count"
				>{ws.result.page?.total ?? 0}
				matches</span
			>
		{/if}
		<span
			class="ml-auto text-sm {statusClass[app.save.status]}"
			role="status"
			data-testid="save-status"
		>
			{STATUS_LABEL[app.save.status]}
		</span>
		<span class="text-sm" data-testid="current-coder">{me?.name ?? app.coderId}</span>
		<Button variant="outline" size="sm" onclick={onSwitch}>Switch coder</Button>
		<Button variant="ghost" size="sm" onclick={() => (exporting = true)}>Export</Button>
		<Button
			variant={shown === "info" ? "secondary" : "ghost"}
			size="sm"
			onclick={() => toggleShown("info")}
			aria-pressed={shown === "info"}
			>Project info</Button
		>
		<Button variant="ghost" size="sm" onclick={onClose}>Close project</Button>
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
		<main class="mx-auto w-full max-w-5xl overflow-y-auto p-4"><ProjectInfo {app} /></main>
	{:else if shown === "compare"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3"><Compare {ws} /></main>
	{:else if shown === "agreement"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3"><Agreement {ws} /></main>
	{:else if shown === "summary"}
		<main class="min-h-0 flex-1 overflow-y-auto p-3"><Summary {ws} fields={info.fields} /></main>
	{:else}
		<Resizable.PaneGroup
			direction="horizontal"
			class="min-h-0 flex-1"
			autoSaveId="annotation-station-workspace"
		>
			<Resizable.Pane defaultSize={70} minSize={30}>
				<main class="flex h-full flex-col gap-3 overflow-y-auto p-3" aria-label="Units">
					<Units {ws} />
				</main>
			</Resizable.Pane>
			<Resizable.Handle withHandle />
			<Resizable.Pane defaultSize={30} minSize={15}>
				<CodebookPanel {ws} />
			</Resizable.Pane>
		</Resizable.PaneGroup>
	{/if}

	<CodePicker
		{ws}
		bind:open={ws.pickerOpen}
		description={ws.target().length === 1
			? "For the current unit."
			: `For ${ws.target().length} selected units.`}
		states={ws.pickerOpen ? ws.codeStates() : new Map()}
		onToggle={(code) => ws.toggleCode(code)}
	/>
	{#if editor}
		<ViewEditor {ws} mode={editor} onClose={() => (editor = null)} />
	{/if}
	{#if offering}
		<Dialog.Root
			open={true}
			onOpenChange={(shown) => {
				if (!shown) offering = false;
			}}
		>
			<Dialog.Content>
				<Dialog.Header>
					<Dialog.Title>Share the new project</Dialog.Title>
					<Dialog.Description>
						The project is only in this browser now. Download it as a bundle (.zip) and unpack it
						into a folder your team shares. In Firefox and Safari the bundle can also be opened as
						it is.
					</Dialog.Description>
				</Dialog.Header>
				<div class="flex gap-2">
					<Button
						onclick={() => {
							app.download({ export: "bundle" });
							offering = false;
						}}
						>Download the bundle</Button
					>
					<Button variant="ghost" onclick={() => (offering = false)}>Later</Button>
				</div>
			</Dialog.Content>
		</Dialog.Root>
	{/if}
	{#if exporting}
		<ExportDialog {ws} onClose={() => (exporting = false)} />
	{/if}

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
