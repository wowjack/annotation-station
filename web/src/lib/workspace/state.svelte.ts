/**
 * What the workspace shows and where the coder is (web/ARCHITECTURE.md §6.2): the view,
 * page, active unit, selection and search. None of it is saved to the project; the last
 * view and position are remembered in this browser (§6.3).
 */
import { SvelteSet } from "svelte/reactivity";
import type { CodebookInfo } from "$lib/core/types/CodebookInfo";
import type { CoderInfo } from "$lib/core/types/CoderInfo";
import type { ConsensusInfo } from "$lib/core/types/ConsensusInfo";
import type { PageInfo } from "$lib/core/types/PageInfo";
import type { Scope } from "$lib/core/types/Scope";
import type { TreeNode } from "$lib/core/types/TreeNode";
import type { ViewDef } from "$lib/core/types/ViewDef";
import type { ViewsInfo } from "$lib/core/types/ViewsInfo";
import type { AppSession } from "$lib/session/app-session.svelte";

/**
 * Where the coder was: a view id and a position in it. Never a unit id: those can be made
 * from the data's id columns, and study data stays out of browser storage (SECURITY.md §7).
 */
interface Remembered {
	view: string | null;
	position: number | null;
}

const storageKey = (projectId: string) => `annotation-station/workspace/${projectId}`;

function remembered(projectId: string): Remembered {
	try {
		const parsed: unknown = JSON.parse(localStorage.getItem(storageKey(projectId)) ?? "null");
		if (parsed && typeof parsed === "object") {
			const { view, position } = parsed as Record<string, unknown>;
			return {
				view: typeof view === "string" ? view : null,
				position:
					Number.isSafeInteger(position) && (position as number) >= 0 ? (position as number) : null,
			};
		}
	} catch {
		// Unavailable or unreadable: start fresh.
	}
	return { view: null, position: null };
}

export class WorkspaceState {
	viewId = $state<string | null>(null);
	page = $state(0);
	activeUnit = $state<string | null>(null);
	readonly selection = new SvelteSet<string>();
	/** Where a shift-click range starts. */
	anchor = $state<string | null>(null);
	search = $state("");
	pickerOpen = $state(false);
	/** The unit whose note `n` edits in the table layout. */
	noteUnit = $state<string | null>(null);
	error = $state<string | null>(null);

	readonly app: AppSession;
	readonly views: ViewsInfo;
	readonly view: ViewDef;
	readonly codebook: CodebookInfo;
	readonly nodes: Map<string, TreeNode & { index: number }>;
	readonly coders: CoderInfo[];
	readonly result: { page: PageInfo | null; error: string | null };

	constructor(app: AppSession) {
		this.app = app;
		this.views = $derived(app.query({ query: "views" }));
		this.view = $derived(
			this.views.views.find((v) => v.id === this.viewId)?.def ??
				this.views.views[0]?.def ??
				this.views.default_view,
		);
		this.codebook = $derived(app.query({ query: "codebook" }));
		this.nodes = $derived(new Map(this.codebook.tree.map((n, index) => [n.id, { ...n, index }])));
		this.coders = $derived(app.query({ query: "project" }).coders);
		this.result = $derived.by(() => {
			try {
				return {
					page: app.query({
						query: "page",
						view: this.view,
						search: this.search || undefined,
						page: this.page,
					}),
					error: null,
				};
			} catch (e) {
				return { page: null, error: e instanceof Error ? e.message : String(e) };
			}
		});
		const last = remembered(app.project.projectId);
		if (last.view && this.views.views.some((v) => v.id === last.view)) this.viewId = last.view;
		else this.viewId = this.views.views[0]?.id ?? null;
		if (last.position !== null) this.goToPosition(last.position);
	}

	/**
	 * Remembers the view and position for the next time this project opens here. A
	 * position inside a search is not kept: the search itself is not.
	 */
	remember(): void {
		const units = this.result.page?.units ?? [];
		const shown = units.find((u) => u.id === this.activeUnit) ?? units[0];
		const saved: Remembered = {
			view: this.viewId,
			position: this.search ? null : (shown?.position ?? null),
		};
		try {
			localStorage.setItem(storageKey(this.app.project.projectId), JSON.stringify(saved));
		} catch {
			// Storage refused: a convenience lost.
		}
	}

	/** Shows the page holding the unit at `position` in the view and makes it active. */
	goToPosition(position: number): void {
		const size = this.result.page?.page_size;
		if (!size) return;
		this.page = Math.floor(position / size);
		this.activeUnit = this.result.page?.units.find((u) => u.position === position)?.id ?? null;
	}

	selectView(id: string | null): void {
		this.viewId = id;
		this.page = 0;
		this.activeUnit = null;
		this.selection.clear();
	}

	setSearch(text: string): void {
		this.search = text;
		this.page = 0;
		this.activeUnit = null;
	}

	nameOf(coder: string): string {
		return this.coders.find((c) => c.id === coder)?.name ?? coder;
	}

	/** The units a screen works on: all, those of the view as shown, or the selected ones. */
	scope(kind: Scope["kind"]): Scope {
		if (kind === "view") return { kind, view: this.view, search: this.search || undefined };
		return kind === "units" ? { kind, ids: [...this.selection] } : { kind };
	}

	/** Who set a consensus, and when. */
	setBy(consensus: ConsensusInfo): string {
		return `Set by ${this.nameOf(consensus.by)}, ${new Date(consensus.t).toLocaleString()}`;
	}

	/** Units a code click applies to: the shown unit in focus; otherwise the selection, or the active unit. */
	target(): string[] {
		const page = this.result.page;
		if (!page) return [];
		if (this.view.layout === "focus") return page.units.slice(0, 1).map((u) => u.id);
		if (this.selection.size > 0) return [...this.selection];
		return this.activeUnit ? [this.activeUnit] : [];
	}

	/** My codes on a unit of the current page. */
	myCodes(unit: string): string[] {
		return this.result.page?.units.find((u) => u.id === unit)?.codes[this.app.coderId] ?? [];
	}

	/** For each code, whether all, some or none of the target units carry it in my coding. */
	codeStates(): Map<string, "all" | "some"> {
		const target = this.target();
		const states = new Map<string, "all" | "some">();
		if (target.length === 0) return states;
		const counts =
			target.length === 1 && this.result.page?.units.some((u) => u.id === target[0])
				? new Map(this.myCodes(target[0] as string).map((c) => [c, 1]))
				: new Map(Object.entries(this.app.query({ query: "selection", units: target }).codes));
		for (const [code, n] of counts) states.set(code, n >= target.length ? "all" : "some");
		return states;
	}

	/** Adds a code to every target unit, or removes it from all if all have it: one command. */
	toggleCode(code: string): void {
		const units = this.target();
		if (units.length === 0) {
			this.error = "Choose a unit first: click one, or select some with their checkboxes.";
			return;
		}
		const all = this.codeStates().get(code) === "all";
		this.run(() =>
			this.app.execute({
				command: "set_codes",
				units,
				add: all ? [] : [code],
				remove: all ? [code] : [],
			}),
		);
	}

	/** Runs a command, showing a refusal instead of throwing it. */
	run(fn: () => unknown): boolean {
		try {
			fn();
			this.error = null;
			return true;
		} catch (e) {
			this.error = e instanceof Error ? e.message : String(e);
			return false;
		}
	}

	/** Units of the current page, in order. */
	pageUnits(): string[] {
		return this.result.page?.units.map((u) => u.id) ?? [];
	}

	/** Moves the active unit within the page (list, table). */
	moveActive(step: number): void {
		const ids = this.pageUnits();
		if (ids.length === 0) return;
		const at = this.activeUnit ? ids.indexOf(this.activeUnit) : -1;
		const next =
			at === -1
				? step > 0
					? 0
					: ids.length - 1
				: Math.min(ids.length - 1, Math.max(0, at + step));
		this.activeUnit = ids[next] ?? null;
	}

	/** Next or previous page (in focus: unit). */
	turn(step: number): void {
		const pages = this.result.page?.pages ?? 0;
		const next = Math.min(Math.max(0, this.page + step), Math.max(0, pages - 1));
		if (next !== this.page) {
			this.page = next;
			this.activeUnit = null;
		}
	}

	/** Checkbox click; with shift, selects the range from the last clicked unit. */
	toggleSelected(unit: string, range: boolean): void {
		const ids = this.pageUnits();
		if (range && this.anchor && ids.includes(this.anchor)) {
			const from = Math.min(ids.indexOf(this.anchor), ids.indexOf(unit));
			const to = Math.max(ids.indexOf(this.anchor), ids.indexOf(unit));
			for (const id of ids.slice(from, to + 1)) this.selection.add(id);
		} else if (this.selection.has(unit)) {
			this.selection.delete(unit);
		} else {
			this.selection.add(unit);
		}
		this.anchor = unit;
		this.activeUnit = unit;
	}

	/** "Select all N in this view". */
	selectAll(): void {
		const all = this.app.query({
			query: "select",
			view: this.view,
			search: this.search || undefined,
		});
		for (const id of all.units) this.selection.add(id);
	}
}
