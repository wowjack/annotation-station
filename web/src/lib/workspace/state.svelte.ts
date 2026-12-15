/**
 * What the workspace shows and where the coder is (web/ARCHITECTURE.md §6.2): the project's
 * setup as this coder walks through it, with their filters, page, active unit, selection
 * and search. None of it is saved to the project; the place and the layout are remembered
 * in this browser (§6.3).
 */
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import type { BookInfo } from "$lib/core/types/BookInfo";
import type { CodebookInfo } from "$lib/core/types/CodebookInfo";
import type { CoderInfo } from "$lib/core/types/CoderInfo";
import type { ConsensusInfo } from "$lib/core/types/ConsensusInfo";
import type { Filter } from "$lib/core/types/Filter";
import type { Layout } from "$lib/core/types/Layout";
import type { OutdatedInfo } from "$lib/core/types/OutdatedInfo";
import type { PageInfo } from "$lib/core/types/PageInfo";
import type { PageUnit } from "$lib/core/types/PageUnit";
import type { PlaceInfo } from "$lib/core/types/PlaceInfo";
import type { ProjectInfo } from "$lib/core/types/ProjectInfo";
import type { Scope } from "$lib/core/types/Scope";
import type { Setup } from "$lib/core/types/Setup";
import type { ShownField } from "$lib/core/types/ShownField";
import type { Step } from "$lib/core/types/Step";
import type { TreeNode } from "$lib/core/types/TreeNode";
import type { ValueInfo } from "$lib/core/types/ValueInfo";
import type { View } from "$lib/core/types/View";
import type { CodeLookup } from "$lib/renderers/references";
import type { AppSession } from "$lib/session/app-session.svelte";

/**
 * Where the coder was. Never a unit id, a filter or a field: those can hold study data,
 * which stays out of browser storage (SECURITY.md §7).
 */
interface Remembered {
	/** The position among all units. */
	position: number | null;
	layout: Layout | null;
	/** The order of the groups, as places in the setup's `group_by`; `null` if unchanged. */
	groups: number[] | null;
	/** Whether the codebook shows everyone side by side; `null` if never chosen. */
	sideBySide: boolean | null;
}

const LAYOUTS: Layout[] = ["focus", "list", "table"];
const isPlace = (n: unknown): n is number => Number.isSafeInteger(n) && (n as number) >= 0;

const storageKey = (projectId: string) => `annotation-station/workspace/${projectId}`;

function remembered(projectId: string): Remembered {
	try {
		const parsed: unknown = JSON.parse(localStorage.getItem(storageKey(projectId)) ?? "null");
		if (parsed && typeof parsed === "object") {
			const { position, layout, groups, sideBySide } = parsed as Record<string, unknown>;
			return {
				position: isPlace(position) ? position : null,
				layout: LAYOUTS.find((l) => l === layout) ?? null,
				groups: Array.isArray(groups) && groups.every(isPlace) ? groups : null,
				sideBySide: typeof sideBySide === "boolean" ? sideBySide : null,
			};
		}
	} catch {
		// Unavailable or unreadable: start fresh.
	}
	return { position: null, layout: null, groups: null, sideBySide: null };
}

/** Who a column of the side-by-side codebook is; `consensus` for the consensus. */
export interface Column {
	id: string;
	name: string;
}

/** The key of the consensus among coders: no coder id can be this (FORMATS §1.3). */
export const CONSENSUS = "consensus";

/** A field's value where an empty one would be invisible. */
export const shownValue = (value: string): string => (value.trim() === "" ? "(empty)" : value);

export class WorkspaceState {
	page = $state(0);
	/**
	 * The units on the page when it was turned to. They stay there even if they no longer
	 * match the filters, so that coding a unit under "no codes" does not take it away.
	 */
	private keep = $state<string[]>([]);
	activeUnit = $state<string | null>(null);
	readonly selection = new SvelteSet<string>();
	/** Where a shift-click range starts. */
	anchor = $state<string | null>(null);
	search = $state("");
	/** The groups one stays in: a value for some of the grouping fields (SPEC §4.8). */
	private chosen = $state<Record<string, string>>({});
	/** What the filter menu is set to (SPEC §4.9). */
	filters = $state<Filter[]>([]);
	/** This coder's layout, once they chose one. */
	private layoutChoice = $state<Layout | null>(null);
	/** This coder's order of the groups, once they chose one. */
	private groupChoice = $state<string[] | null>(null);
	pickerOpen = $state(false);
	private sideBySideChoice = $state<boolean | null>(null);
	/** The unit whose comments and flag `n` opens in the table layout. */
	commentUnit = $state<string | null>(null);
	/** New comments being written, by unit, so turning the page does not lose them. */
	readonly commentDrafts = new SvelteMap<string, string>();
	error = $state<string | null>(null);

	readonly app: AppSession;
	readonly info: ProjectInfo;
	/** What the project says its columns are for. */
	readonly setup: Setup;
	/** Every unit, in the order and groups this coder walks through. */
	readonly everything: View;
	/** The units shown: those that match the filters and the search, in the groups one stays in. */
	readonly view: View;
	/** The fields units are grouped by, outermost first. */
	readonly groupFields: string[];
	/** The groups one stays in that count: those of fields that group units. */
	readonly within: Record<string, string>;
	/** Where the unit one looks at is in the groups, and where one can go from there. */
	readonly place: PlaceInfo | null;
	readonly codebook: CodebookInfo;
	/** Every codebook of the project, oldest first. */
	readonly books: BookInfo[];
	/** My codes of the current unit if I coded it with another codebook than mine. */
	readonly outdated: OutdatedInfo | null;
	readonly nodes: Map<string, TreeNode & { index: number }>;
	/** The live codes of my codebook by name, for text that names them as `[[name]]`. */
	readonly codeLookup: CodeLookup;
	readonly coders: CoderInfo[];
	readonly result: { page: PageInfo | null; error: string | null };
	/** The fields shown of a unit, and those that are columns of a table. */
	readonly tableFields: ShownField[];
	/** The one unit that a code click applies to, if it is one and on this page. */
	readonly currentUnit: PageUnit | null;
	/** For each code on it, who applied it; `consensus` for the consensus. */
	readonly appliedBy: Map<string, string[]>;
	/** The columns of the side-by-side codebook: me, then the others, then the consensus. */
	readonly columns: Column[];

	constructor(app: AppSession) {
		this.app = app;
		this.info = $derived(app.query({ query: "project" }));
		this.setup = $derived(this.info.setup);
		this.tableFields = $derived(this.setup.show.filter((f) => f.table));
		this.groupFields = $derived.by(() => {
			const all = this.setup.group_by;
			const chosen = this.groupChoice;
			// A choice made before the setup changed may name other fields.
			return chosen?.length === all.length && all.every((f) => chosen.includes(f)) ? chosen : all;
		});
		this.within = $derived(
			Object.fromEntries(
				Object.entries(this.chosen).filter(([field]) => this.groupFields.includes(field)),
			),
		);
		this.everything = $derived({
			filters: [],
			group_by: this.groupFields,
			order: this.setup.order,
			page_size: this.layout === "focus" ? 1 : this.setup.page_size,
		});
		this.view = $derived(this.viewWith(this.filters, this.within));
		this.codebook = $derived(app.query({ query: "codebook" }));
		this.books = $derived(app.query({ query: "codebooks" }).books);
		this.nodes = $derived(new Map(this.codebook.tree.map((n, index) => [n.id, { ...n, index }])));
		this.codeLookup = $derived.by(() => {
			const byName = new Map<string, TreeNode>();
			for (const n of this.codebook.tree)
				if (n.kind === "code" && !byName.has(n.name)) byName.set(n.name, n);
			return { find: (name: string) => byName.get(name) ?? null };
		});
		this.coders = $derived(this.info.coders);
		this.result = $derived.by(() => {
			try {
				const ask = (page: number) =>
					app.query({ query: "page", view: this.view, keep: this.keep, page });
				const asked = ask(this.page);
				// Units before the ones on the screen can leave or join, through a teammate's
				// change: the page to show is the one the screen's units are on now.
				const shown = this.keep[0];
				if (shown && !asked.units.some((u) => u.id === shown)) {
					const at = app.query({ query: "locate", view: this.view, keep: this.keep, unit: shown });
					if (at.page !== null) return { page: ask(at.page), error: null };
				}
				// Units can leave while one looks at the last page.
				const past = asked.units.length === 0 && asked.pages > 0;
				return { page: past ? ask(asked.pages - 1) : asked, error: null };
			} catch (e) {
				return { page: null, error: e instanceof Error ? e.message : String(e) };
			}
		});
		this.place = $derived.by(() => {
			const unit = this.shownUnit?.id;
			return unit ? app.query({ query: "place", ...this.from(unit) }) : null;
		});
		this.currentUnit = $derived.by(() => {
			const target = this.target();
			return target.length === 1
				? (this.result.page?.units.find((u) => u.id === target[0]) ?? null)
				: null;
		});
		this.outdated = $derived.by(() => {
			const unit = this.currentUnit?.id;
			if (!unit || this.info.outdated === 0) return null;
			const found = app.query({ query: "outdated", unit });
			return found.codebook ? found : null;
		});
		this.appliedBy = $derived.by(() => {
			const by = new Map<string, string[]>();
			const unit = this.currentUnit;
			const codings = Object.entries(unit?.codes ?? {});
			if (unit?.consensus) codings.push([CONSENSUS, unit.consensus.codes]);
			for (const [coder, codes] of codings)
				for (const code of codes ?? []) by.set(code, [...(by.get(code) ?? []), coder]);
			return by;
		});
		this.columns = $derived.by(() => {
			const consensus = { id: CONSENSUS, name: "Consensus" };
			const me = this.coders.filter((c) => c.id === app.coderId);
			const others = this.coders.filter((c) => c.id !== app.coderId);
			return [...me, ...others, consensus];
		});
		const last = remembered(app.project.projectId);
		this.sideBySideChoice = last.sideBySide;
		this.layoutChoice = last.layout;
		const places = last.groups;
		if (places && new Set(places).size === places.length)
			this.groupChoice = places.map((i) => this.setup.group_by[i] ?? "");
		// Everybody starts with the setup's filters (SPEC §4.9).
		this.filters = $state.snapshot(this.setup.filters ?? []) as Filter[];
		this.goToPosition(this.startingPosition(last.position), last.position !== null);
	}

	/**
	 * Where the remembered place is among the units shown: the place is one among all units,
	 * and the setup's filters may leave that unit out, which starts from the first one.
	 */
	private startingPosition(position: number | null): number {
		if (position === null || this.view.filters.length === 0) return position ?? 0;
		const there = this.app.query({
			query: "page",
			view: { ...this.everything, page_size: 1 },
			page: position,
		}).units[0];
		return (there && this.locate(there.id, this.view)) ?? 0;
	}

	/** Whether the codebook shows everyone side by side: by default, once there are others. */
	get sideBySide(): boolean {
		return this.sideBySideChoice ?? this.coders.length > 1;
	}

	set sideBySide(on: boolean) {
		this.sideBySideChoice = on;
	}

	get layout(): Layout {
		return this.layoutChoice ?? this.setup.layout;
	}

	set layout(layout: Layout) {
		this.stay(() => {
			this.layoutChoice = layout;
		});
	}

	/** The units in this coder's order that match all of this and the search. */
	private viewWith(filters: Filter[], within: Record<string, string>): View {
		const groups: Filter[] = Object.entries(within).map(([field, value]) => ({
			kind: "field_is",
			field,
			values: [value],
		}));
		const search: Filter[] = this.search ? [{ kind: "text", query: this.search }] : [];
		return { ...this.everything, filters: [...filters, ...groups, ...search] };
	}

	/** The unit one is looking at: the active one, or the first on the page. */
	get shownUnit(): PageUnit | null {
		const units = this.result.page?.units ?? [];
		return units.find((u) => u.id === this.activeUnit) ?? units[0] ?? null;
	}

	private locate(unit: string, view: View): number | null {
		return this.app.query({ query: "locate", view, unit }).position;
	}

	/**
	 * Remembers the place for the next time this project opens here: the one among all
	 * units, whatever the filters, the search and the groups one stays in are, which are not kept.
	 */
	remember(): void {
		const groups = this.setup.group_by;
		const shown = this.shownUnit;
		const saved: Remembered = {
			position:
				shown && this.view.filters.length > 0
					? this.locate(shown.id, this.everything)
					: (shown?.position ?? null),
			layout: this.layoutChoice,
			groups:
				this.groupFields === groups ? null : this.groupFields.map((field) => groups.indexOf(field)),
			sideBySide: this.sideBySideChoice,
		};
		try {
			localStorage.setItem(storageKey(this.app.project.projectId), JSON.stringify(saved));
		} catch {
			// Storage refused: a convenience lost.
		}
	}

	/** Shows the page holding the unit at `position` and, if asked, makes it active. */
	goToPosition(position: number, activate = true): void {
		this.keep = [];
		this.page = Math.floor(position / this.view.page_size);
		const units = this.result.page?.units ?? [];
		this.keep = units.map((u) => u.id);
		this.activeUnit = (activate && units.find((u) => u.position === position)?.id) || null;
	}

	/**
	 * Makes a change to what is shown. Stays on the current unit if it is still among the
	 * units shown, and starts from the first one otherwise.
	 */
	stay(change: () => void): void {
		const unit = this.shownUnit;
		change();
		const at = unit && !this.result.error ? this.locate(unit.id, this.view) : null;
		this.goToPosition(at ?? 0, at !== null);
	}

	setSearch(text: string): void {
		this.search = text;
		this.goToPosition(0, false);
	}

	setFilters(filters: Filter[]): void {
		this.stay(() => {
			this.filters = filters;
		});
	}

	/** Puts a grouping field before the one it is in: person by person, not task by task. */
	raiseGroup(level: number): void {
		const next = [...this.groupFields];
		const [field] = next.splice(level, 1);
		if (field) next.splice(level - 1, 0, field);
		this.stay(() => {
			this.groupChoice = next;
		});
	}

	/** What the queries about a unit's place need to know. */
	private from(unit: string) {
		return {
			view: this.viewWith(this.filters, {}),
			within: this.within,
			keep: this.keep,
			unit,
		};
	}

	/** The groups beside the current one at a level of the place, or the units of its group. */
	beside(level: number): Step[] {
		const unit = this.shownUnit?.id;
		return unit ? this.app.query({ query: "beside", level, ...this.from(unit) }).steps : [];
	}

	/** Goes to another group, or unit, at a level of the place. */
	go(level: number, step: Step): void {
		const field = this.groupFields[level];
		const leaving = field !== undefined && field in this.within;
		if (!leaving && this.pageUnits().includes(step.unit)) {
			this.activeUnit = step.unit;
			return;
		}
		// Going on from a group one stays in is staying in the next one.
		if (leaving) this.chosen = { ...this.chosen, [field]: step.value };
		this.goToPosition(this.locate(step.unit, this.view) ?? 0);
	}

	/** Goes to the next unit I have not coded. */
	goToUncoded(): void {
		const step = this.place?.next_uncoded;
		if (step) this.go(this.groupFields.length, step);
	}

	/** Stays in the current group of a field, or no longer does. */
	stayWithin(field: string, on: boolean): void {
		const { [field]: _, ...others } = this.chosen;
		const value = this.shownUnit?.group[this.groupFields.indexOf(field)];
		this.stay(() => {
			this.chosen = on && value !== undefined ? { ...others, [field]: value } : others;
		});
	}

	/** Shows every unit again. */
	showAll(): void {
		this.stay(() => {
			this.filters = [];
			this.chosen = {};
			this.search = "";
		});
	}

	/**
	 * The values a filter on a field can have, with the units each would leave given
	 * everything but the filter itself: all values with none if the rest leaves nothing.
	 */
	filterValues(field: string, filter: number): ValueInfo[] {
		const others = this.filters.filter((_, i) => i !== filter);
		const left = this.values(field, this.viewWith(others, this.within));
		if (left.length > 0) return left;
		return this.values(field, this.everything).map((v) => ({ ...v, units: 0 }));
	}

	private values(field: string, view: View): ValueInfo[] {
		return this.app.query({ query: "values", view, field }).values;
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

	/** The units shown, in words. */
	get viewLabel(): string {
		const filters = this.result.page?.filters ?? [];
		return filters.length > 0 ? `Units where: ${filters.join("; ")}` : "Units shown (all)";
	}

	nameOf(coder: string): string {
		if (coder === CONSENSUS) return "Consensus";
		return this.info.coders.find((c) => c.id === coder)?.name ?? coder;
	}

	/** The units a screen works on: all, those shown, or the selected ones. */
	scope(kind: Scope["kind"]): Scope {
		if (kind === "view") return { kind, view: this.view };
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
		if (this.layout === "focus") return page.units.slice(0, 1).map((u) => u.id);
		if (this.selection.size > 0) return [...this.selection];
		return this.activeUnit ? [this.activeUnit] : [];
	}

	/** My codes on a unit of the current page. */
	myCodes(unit: string): string[] {
		const found = this.result.page?.units.find((u) => u.id === unit);
		return found?.codes[this.app.coderId] ?? [];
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
	turn(step: -1 | 1): void {
		const now = this.result.page;
		const next = (now?.page ?? 0) + step;
		if (!now || next < 0 || next >= now.pages) return;
		// By unit, not by number: what was coded on this page may leave it now.
		const there = this.app.query({ query: "page", view: this.view, keep: this.keep, page: next });
		const first = there.units[0];
		this.goToPosition((first && this.locate(first.id, this.view)) ?? 0, false);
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

	/** "Select all N shown". */
	selectAll(): void {
		const all = this.app.query({ query: "select", view: this.view, keep: this.keep });
		for (const id of all.units) this.selection.add(id);
	}
}
