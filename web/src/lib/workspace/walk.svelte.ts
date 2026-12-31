/**
 * The units shown and the coder's place among them (web/ARCHITECTURE.md §6.2): the filters,
 * the search, the groups one stays in, the order of the groups, the layout, the page and the
 * active unit.
 */
import type {
	Filter,
	Layout,
	PageInfo,
	PageUnit,
	Setup,
	Step,
	ValueInfo,
	View,
} from "$lib/core/types";
import { messageOf } from "$lib/errors";
import type { AppSession } from "$lib/session/app-session.svelte";
import type { Remembered } from "./remembered";

/** A field's value where an empty one would be invisible. */
export const shownValue = (value: string): string => (value.trim() === "" ? "(empty)" : value);

export class Walk {
	private page = $state(0);
	/**
	 * The units on the page when it was turned to. They stay there even if they no longer
	 * match the filters, so that coding a unit under "not coded" does not take it away.
	 */
	private keep = $state<string[]>([]);
	activeUnit = $state<string | null>(null);
	private searched = $state("");
	/** What is in the search field, a moment ahead of what is searched. */
	typed = $state("");
	private typing: ReturnType<typeof setTimeout> | undefined;
	/** The groups one stays in: a value for some of the grouping fields (SPEC §4.8). */
	private chosen = $state<Record<string, string>>({});
	/** What the filter menu is set to (SPEC §4.9). */
	filters = $state<Filter[]>([]);
	/** This coder's layout, once they chose one. */
	private layoutChoice = $state<Layout | null>(null);
	/** This coder's order of the groups, once they chose one. */
	private groupChoice = $state<string[] | null>(null);

	/** The fields units are grouped by, outermost first. */
	readonly groupFields = $derived.by(() => {
		const all = this.setup().group_by;
		const chosen = this.groupChoice;
		// A choice made before the setup changed may name other fields.
		return chosen?.length === all.length && all.every((f) => chosen.includes(f)) ? chosen : all;
	});
	/** The groups one stays in that count: those of fields that group units. */
	readonly within = $derived(
		Object.fromEntries(
			Object.entries(this.chosen).filter(([field]) => this.groupFields.includes(field)),
		),
	);
	/** Every unit, in the order and groups this coder walks through. */
	readonly everything = $derived.by(
		(): View => ({
			filters: [],
			group_by: this.groupFields,
			order: this.setup().order,
			page_size: this.layout === "focus" ? 1 : this.setup().page_size,
		}),
	);
	/** The units shown: those that match the filters and the search, in the groups one stays in. */
	readonly view = $derived(this.viewWith(this.filters, this.within));
	readonly result = $derived.by((): { page: PageInfo | null; error: string | null } => {
		try {
			const ask = (page: number) =>
				this.app.query({ query: "page", view: this.view, keep: this.keep, page });
			const asked = ask(this.page);
			// Units before the ones on the screen can leave or join, when one codes units selected
			// on other pages: the page to show is the one the screen's units are on now.
			const shown = this.keep[0];
			if (shown && !asked.units.some((u) => u.id === shown)) {
				const { view, keep } = this;
				const at = this.app.query({ query: "locate", view, keep, unit: shown });
				if (at.page !== null) return { page: ask(at.page), error: null };
			}
			// Units can leave while one looks at the last page.
			const past = asked.units.length === 0 && asked.pages > 0;
			return { page: past ? ask(asked.pages - 1) : asked, error: null };
		} catch (e) {
			return { page: null, error: messageOf(e) };
		}
	});
	/** Where the unit one looks at is in the groups, and where one can go from there. */
	readonly place = $derived.by(() => {
		const unit = this.shownUnit?.id;
		return unit ? this.app.query({ query: "place", ...this.from(unit) }) : null;
	});

	/**
	 * `setup` says what the project's columns are for now, and `last` where the coder was. If they
	 * come from another state of the project, `unit` says so: units may have come before it.
	 */
	constructor(
		private readonly app: AppSession,
		private readonly setup: () => Setup,
		last: Remembered,
		unit: string | null,
	) {
		this.layoutChoice = last.layout;
		const places = last.groups;
		if (places && new Set(places).size === places.length)
			this.groupChoice = places.map((i) => setup().group_by[i] ?? "");
		// Everybody starts with the setup's filters (SPEC §4.9).
		this.filters = $state.snapshot(setup().filters ?? []) as Filter[];
		const at = unit === null ? null : this.locate(unit, this.view);
		if (at !== null) this.goToPosition(at);
		else this.goToPosition(this.startingPosition(last.position), last.position !== null);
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

	get layout(): Layout {
		return this.layoutChoice ?? this.setup().layout;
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
	 * The place to remember: the one among all units, whatever the filters, the search and the
	 * groups one stays in are, which are not kept.
	 */
	whereabouts(): Pick<Remembered, "position" | "layout" | "groups"> {
		const groups = this.setup().group_by;
		const shown = this.shownUnit;
		return {
			position:
				shown && this.view.filters.length > 0
					? this.locate(shown.id, this.everything)
					: (shown?.position ?? null),
			layout: this.layoutChoice,
			groups:
				this.groupFields === groups ? null : this.groupFields.map((field) => groups.indexOf(field)),
		};
	}

	/**
	 * Shows the page holding the unit at `position` and, if asked, makes it active. After the last
	 * unit, that one is meant.
	 */
	goToPosition(position: number, activate = true): void {
		this.keep = [];
		this.page = Math.floor(position / this.view.page_size);
		const shown = this.result.page;
		this.page = shown?.page ?? 0;
		const units = shown?.units ?? [];
		this.keep = units.map((u) => u.id);
		const at = units.find((u) => u.position === position) ?? units.at(-1);
		this.activeUnit = (activate && at?.id) || null;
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

	/** What only units that have it are shown for; empty for all. */
	get search(): string {
		return this.searched;
	}

	/** Searches for this from now on, whatever was being typed. */
	private set search(text: string) {
		clearTimeout(this.typing);
		this.searched = text;
		this.typed = text;
	}

	setSearch(text: string): void {
		this.search = text;
		this.goToPosition(0, false);
	}

	/** Searches for what is typed once nothing more was for a moment. */
	type(text: string): void {
		clearTimeout(this.typing);
		this.typed = text;
		this.typing = setTimeout(() => this.setSearch(text), 200);
	}

	/** For when the search field goes away: what was just typed is not searched for any more. */
	stopTyping(): void {
		clearTimeout(this.typing);
		this.typed = this.searched;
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

	/** Shows the units that match one filter, whatever was picked before, from the first one. */
	showOnly(filter: Filter): void {
		this.filters = [filter];
		this.chosen = {};
		this.search = "";
		this.goToPosition(0);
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
	 * everything but the filter itself: all values with none if the rest leaves nothing. There are
	 * none if the filters cannot be used, which `result.error` is about.
	 */
	filterValues(field: string, filter: number): ValueInfo[] {
		const others = this.filters.filter((_, i) => i !== filter);
		try {
			const left = this.values(field, this.viewWith(others, this.within));
			if (left.length > 0) return left;
			return this.values(field, this.everything).map((v) => ({ ...v, units: 0 }));
		} catch {
			return [];
		}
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

	/** The ids of all units shown. */
	allUnits(): string[] {
		return this.app.query({ query: "select", view: this.view, keep: this.keep }).units;
	}

	/** Next or previous page (in focus: unit). */
	turn(step: -1 | 1): void {
		const now = this.result.page;
		const next = (now?.page ?? 0) + step;
		if (!now || next < 0 || next >= now.pages) return;
		this.goToPosition(this.startOf(next, step, now) ?? (step > 0 ? now.total : 0), false);
	}

	/**
	 * Where the first unit of a page is once the page is turned: what was coded on the one shown
	 * can leave it then. So can all of the next one, if others came before them meanwhile; then it
	 * is the page after that.
	 */
	private startOf(page: number, step: -1 | 1, { pages }: PageInfo): number | null {
		const { view, keep } = this;
		for (let at = page; at >= 0 && at < pages; at += step) {
			for (const unit of this.app.query({ query: "page", view, keep, page: at }).units) {
				const position = this.locate(unit.id, view);
				if (position !== null) return position;
			}
		}
		return null;
	}
}
