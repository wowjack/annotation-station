/**
 * What the workspace works with (web/ARCHITECTURE.md §6.2): the project and its codebook, the
 * units this coder walks through (`Walk`), the selection, and what a code click applies to.
 * None of it is saved to the project; the place and the layout are remembered in this browser
 * (§6.3).
 */
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import type { BookInfo } from "$lib/core/types/BookInfo";
import type { CodebookInfo } from "$lib/core/types/CodebookInfo";
import type { CoderInfo } from "$lib/core/types/CoderInfo";
import type { ConsensusInfo } from "$lib/core/types/ConsensusInfo";
import type { OutdatedInfo } from "$lib/core/types/OutdatedInfo";
import type { PageUnit } from "$lib/core/types/PageUnit";
import type { ProjectInfo } from "$lib/core/types/ProjectInfo";
import type { Scope } from "$lib/core/types/Scope";
import type { Setup } from "$lib/core/types/Setup";
import type { ShownField } from "$lib/core/types/ShownField";
import type { TreeNode } from "$lib/core/types/TreeNode";
import { messageOf } from "$lib/errors";
import type { CodeLookup } from "$lib/renderers/references";
import type { AppSession } from "$lib/session/app-session.svelte";
import { remember, remembered } from "./remembered";
import { Walk } from "./walk.svelte";

/** Who a column of the side-by-side codebook is; `consensus` for the consensus. */
export interface Column {
	id: string;
	name: string;
}

/** The key of the consensus among coders: no coder id can be this (FORMATS §1.3). */
export const CONSENSUS = "consensus";

export class WorkspaceState {
	readonly selection = new SvelteSet<string>();
	/** Where a shift-click range starts. */
	private anchor: string | null = null;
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
	readonly walk: Walk;
	readonly codebook: CodebookInfo;
	/** Every codebook of the project, oldest first. */
	readonly books: BookInfo[];
	/** My codes of the current unit if I coded it with another codebook than mine. */
	readonly outdated: OutdatedInfo | null;
	readonly nodes: Map<string, TreeNode & { index: number }>;
	/** The live codes of my codebook by name, for text that names them as `[[name]]`. */
	readonly codeLookup: CodeLookup;
	readonly coders: CoderInfo[];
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
		this.currentUnit = $derived.by(() => {
			const target = this.target();
			return target.length === 1
				? (this.walk.result.page?.units.find((u) => u.id === target[0]) ?? null)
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
		this.walk = new Walk(app, () => this.setup, last);
	}

	/** Whether the codebook shows everyone side by side: by default, once there are others. */
	get sideBySide(): boolean {
		return this.sideBySideChoice ?? this.coders.length > 1;
	}

	set sideBySide(on: boolean) {
		this.sideBySideChoice = on;
	}

	/** Remembers the place for the next time this project opens here. */
	remember(): void {
		remember(this.app.project.projectId, {
			...this.walk.whereabouts(),
			sideBySide: this.sideBySideChoice,
		});
	}

	nameOf(coder: string): string {
		if (coder === CONSENSUS) return "Consensus";
		return this.info.coders.find((c) => c.id === coder)?.name ?? coder;
	}

	/** The units a screen works on: all, those shown, or the selected ones. */
	scope(kind: Scope["kind"]): Scope {
		if (kind === "view") return { kind, view: this.walk.view };
		return kind === "units" ? { kind, ids: [...this.selection] } : { kind };
	}

	/** Who set a consensus, and when. */
	setBy(consensus: ConsensusInfo): string {
		return `Set by ${this.nameOf(consensus.by)}, ${new Date(consensus.t).toLocaleString()}`;
	}

	/** Units a code click applies to: the shown unit in focus; otherwise the selection, or the active unit. */
	target(): string[] {
		const page = this.walk.result.page;
		if (!page) return [];
		if (this.walk.layout === "focus") return page.units.slice(0, 1).map((u) => u.id);
		if (this.selection.size > 0) return [...this.selection];
		return this.walk.activeUnit ? [this.walk.activeUnit] : [];
	}

	/** My codes on a unit of the current page. */
	myCodes(unit: string): string[] {
		const found = this.walk.result.page?.units.find((u) => u.id === unit);
		return found?.codes[this.app.coderId] ?? [];
	}

	/** For each code, whether all, some or none of the target units carry it in my coding. */
	codeStates(): Map<string, "all" | "some"> {
		const target = this.target();
		const states = new Map<string, "all" | "some">();
		if (target.length === 0) return states;
		const counts =
			target.length === 1 && this.walk.result.page?.units.some((u) => u.id === target[0])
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
			this.error = messageOf(e);
			return false;
		}
	}

	/** Checkbox click; with shift, selects the range from the last clicked unit. */
	toggleSelected(unit: string, range: boolean): void {
		const ids = this.walk.pageUnits();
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
		this.walk.activeUnit = unit;
	}

	/** "Select all N shown". */
	selectAll(): void {
		for (const id of this.walk.allUnits()) this.selection.add(id);
	}
}
