/**
 * What the workspace shows and where the coder is (web/ARCHITECTURE.md §6.2): the view,
 * page, active unit, selection and search. None of it is saved to the project; the last
 * view and position are remembered in this browser (§6.3).
 */
import { SvelteSet } from "svelte/reactivity";
import type { CodebookInfo } from "$lib/core/types/CodebookInfo";
import type { CoderInfo } from "$lib/core/types/CoderInfo";
import type { ConsensusInfo } from "$lib/core/types/ConsensusInfo";
import type { Grouping } from "$lib/core/types/Grouping";
import type { PageInfo } from "$lib/core/types/PageInfo";
import type { PageUnit } from "$lib/core/types/PageUnit";
import type { Scope } from "$lib/core/types/Scope";
import type { TreeNode } from "$lib/core/types/TreeNode";
import type { ValueInfo } from "$lib/core/types/ValueInfo";
import type { ViewDef } from "$lib/core/types/ViewDef";
import type { ViewsInfo } from "$lib/core/types/ViewsInfo";
import type { AppSession } from "$lib/session/app-session.svelte";
import { type Comparison, compareCodings } from "./comparison";

/**
 * Where the coder was: a view id and a position in it. Never a unit id: those can be made
 * from the data's id columns, and study data stays out of browser storage (SECURITY.md §7).
 */
interface Remembered {
	view: string | null;
	position: number | null;
	/** Whether the codebook shows everyone side by side; `null` if never chosen. */
	sideBySide: boolean | null;
}

const storageKey = (projectId: string) => `annotation-station/workspace/${projectId}`;

function remembered(projectId: string): Remembered {
	try {
		const parsed: unknown = JSON.parse(localStorage.getItem(storageKey(projectId)) ?? "null");
		if (parsed && typeof parsed === "object") {
			const { view, position, sideBySide } = parsed as Record<string, unknown>;
			return {
				view: typeof view === "string" ? view : null,
				position:
					Number.isSafeInteger(position) && (position as number) >= 0 ? (position as number) : null,
				sideBySide: typeof sideBySide === "boolean" ? sideBySide : null,
			};
		}
	} catch {
		// Unavailable or unreadable: start fresh.
	}
	return { view: null, position: null, sideBySide: null };
}

/** The fields a view groups by, outermost first. */
export const groupFields = (by: Grouping | null): string[] =>
	by === null ? [] : typeof by === "string" ? [by] : by;

/** A field's value where an empty one would be invisible. */
export const shownValue = (value: string): string => (value.trim() === "" ? "(empty)" : value);

export class WorkspaceState {
	viewId = $state<string | null>(null);
	page = $state(0);
	activeUnit = $state<string | null>(null);
	readonly selection = new SvelteSet<string>();
	/** Where a shift-click range starts. */
	anchor = $state<string | null>(null);
	search = $state("");
	/** What the pickers above the units are set to: a value per field (SPEC §4.8). */
	private chosen = $state<Record<string, string>>({});
	pickerOpen = $state(false);
	private sideBySideChoice = $state<boolean | null>(null);
	/** The unit whose note `n` edits in the table layout. */
	noteUnit = $state<string | null>(null);
	error = $state<string | null>(null);

	readonly app: AppSession;
	readonly views: ViewsInfo;
	readonly view: ViewDef;
	readonly groupFields: string[];
	/** The choices that count: those for fields the view groups by. */
	readonly narrow: Record<string, string>;
	readonly codebook: CodebookInfo;
	readonly nodes: Map<string, TreeNode & { index: number }>;
	readonly coders: CoderInfo[];
	readonly result: { page: PageInfo | null; error: string | null };
	/** The one unit that a code click applies to, if it is one and on this page. */
	readonly currentUnit: PageUnit | null;
	/** Everyone's codes on it. */
	readonly comparison: Comparison;
	/** The columns of the side-by-side codebook: me, then the others. */
	readonly columns: CoderInfo[];

	constructor(app: AppSession) {
		this.app = app;
		this.views = $derived(app.query({ query: "views" }));
		this.view = $derived(
			this.views.views.find((v) => v.id === this.viewId)?.def ??
				this.views.views[0]?.def ??
				this.views.default_view,
		);
		this.groupFields = $derived(groupFields(this.view.group_by));
		this.narrow = $derived(
			Object.fromEntries(
				Object.entries(this.chosen).filter(([field]) => this.groupFields.includes(field)),
			),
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
						...this.narrowing,
						page: this.page,
					}),
					error: null,
				};
			} catch (e) {
				return { page: null, error: e instanceof Error ? e.message : String(e) };
			}
		});
		this.currentUnit = $derived.by(() => {
			const target = this.target();
			return target.length === 1
				? (this.result.page?.units.find((u) => u.id === target[0]) ?? null)
				: null;
		});
		this.comparison = $derived(compareCodings(this.currentUnit?.codes ?? {}));
		this.columns = $derived([
			...this.coders.filter((c) => c.id === app.coderId),
			...this.coders.filter((c) => c.id !== app.coderId),
		]);
		const last = remembered(app.project.projectId);
		this.sideBySideChoice = last.sideBySide;
		if (last.view && this.views.views.some((v) => v.id === last.view)) this.viewId = last.view;
		else this.viewId = this.views.views[0]?.id ?? null;
		if (last.position !== null) this.goToPosition(last.position);
	}

	/** Whether the codebook shows everyone side by side: by default, once there are others. */
	get sideBySide(): boolean {
		return this.sideBySideChoice ?? this.coders.length > 1;
	}

	set sideBySide(on: boolean) {
		this.sideBySideChoice = on;
	}

	/** The search and the picked groups, as every query of the view takes them. */
	private get narrowing(): { search?: string; narrow: Record<string, string> } {
		return { search: this.search || undefined, narrow: this.narrow };
	}

	/**
	 * Remembers the view and position for the next time this project opens here. A
	 * position inside a search is not kept: the search itself is not. Nor are the picked
	 * groups, which are study data: the position kept is the one in the whole view.
	 */
	remember(): void {
		const units = this.result.page?.units ?? [];
		const shown = units.find((u) => u.id === this.activeUnit) ?? units[0];
		const position = () =>
			shown && Object.keys(this.narrow).length > 0
				? this.app.query({ query: "locate", view: this.view, unit: shown.id }).position
				: (shown?.position ?? null);
		const saved: Remembered = {
			view: this.viewId,
			position: this.search ? null : position(),
			sideBySide: this.sideBySideChoice,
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

	/** The values a picker offers, given the search and the other pickers. */
	values(field: string): ValueInfo[] {
		return this.app.query({ query: "values", view: this.view, ...this.narrowing, field }).values;
	}

	/**
	 * Shows only the units with this value, or all again with `null`. Stays on the current
	 * unit if it is still shown, and starts from the first one otherwise.
	 */
	choose(field: string, value: string | null): void {
		const units = this.result.page?.units ?? [];
		const unit = units.find((u) => u.id === this.activeUnit) ?? units[0];
		const { [field]: _, ...others } = this.chosen;
		this.chosen = value === null ? others : { ...others, [field]: value };
		this.page = 0;
		this.activeUnit = null;
		if (!unit) return;
		const at = this.app.query({
			query: "locate",
			view: this.view,
			...this.narrowing,
			unit: unit.id,
		});
		if (at.position !== null) this.goToPosition(at.position);
	}

	/** Whether a group starts with the unit at this index of a list. */
	startsGroup(units: PageUnit[], i: number): boolean {
		const key = (u?: PageUnit) => JSON.stringify(u?.group);
		return this.groupFields.length > 0 && (i === 0 || key(units[i - 1]) !== key(units[i]));
	}

	/** A unit's group in words. */
	groupLabel(unit: PageUnit): string {
		return this.groupFields
			.map((field, i) => `${field}: ${shownValue(unit.group[i] ?? "")}`)
			.join(" · ");
	}

	/** The view in words, with what narrows it. */
	get viewLabel(): string {
		const picked = Object.entries(this.narrow)
			.map(([field, value]) => `${field} is "${value}"`)
			.join(" and ");
		return [
			`View "${this.view.name}"`,
			picked && `where ${picked}`,
			this.search && `matching "${this.search}"`,
		]
			.filter(Boolean)
			.join(" ");
	}

	nameOf(coder: string): string {
		return this.coders.find((c) => c.id === coder)?.name ?? coder;
	}

	/** The units a screen works on: all, those of the view as shown, or the selected ones. */
	scope(kind: Scope["kind"]): Scope {
		if (kind === "view") return { kind, view: this.view, ...this.narrowing };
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
			...this.narrowing,
		});
		for (const id of all.units) this.selection.add(id);
	}
}
