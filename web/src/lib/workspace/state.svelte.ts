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
import type { SelectionInfo } from "$lib/core/types/SelectionInfo";
import type { Setup } from "$lib/core/types/Setup";
import type { ShownField } from "$lib/core/types/ShownField";
import type { TreeNode } from "$lib/core/types/TreeNode";
import type { Work } from "$lib/core/types/Work";
import { messageOf } from "$lib/errors";
import { MergeState } from "$lib/merge/state.svelte";
import type { CodeLookup } from "$lib/renderers/references";
import type { AppSession } from "$lib/session/app-session.svelte";
import { remember, remembered } from "./remembered";
import { Walk } from "./walk.svelte";

/** Who a column of the side-by-side codebook is; `consensus` for the consensus. */
export interface Column {
	id: string;
	name: string;
}

/**
 * Which units a screen works on (SPEC §7.1): a scope of the core, the current unit, or those of
 * the last merge.
 */
export type ScopeKind = Scope["kind"] | "current" | "merged";

/** The key of the consensus among coders: no coder id can be this (FORMATS §1.3). */
export const CONSENSUS = "consensus";

/**
 * Whether nothing applies to all, some or none of the units a click is for; `coded` if all of
 * them have codes, which would have to go first.
 */
export type Nothing = "all" | "some" | "none" | "coded";

export class WorkspaceState {
	readonly selection = new SvelteSet<string>();
	/** Where a shift-click range starts. */
	private anchor: string | null = null;
	pickerOpen = $state(false);
	private sideBySideChoice = $state<boolean | null>(null);
	/** The unit whose comments and flag `n` opens in the table layout. */
	commentUnit = $state<string | null>(null);
	/** The code or group whose comments are open in the codebook panel. */
	commentNode = $state<string | null>(null);
	/** New comments being written, by the box they are in, so turning the page does not lose them. */
	readonly commentDrafts = new SvelteMap<string, string>();
	/** What I last said is still right, and what I was looking at when I did. */
	private right = $state.raw({ units: [] as string[], revision: 0, target: "" });
	error = $state<string | null>(null);

	readonly app: AppSession;
	readonly info: ProjectInfo;
	/** What the project says its columns are for. */
	readonly setup: Setup;
	readonly walk: Walk;
	/** The project file I am merging, or merged last. */
	readonly merge: MergeState;
	/** The units that codes came in on with it, those that count. */
	readonly merged: string[];
	readonly codebook: CodebookInfo;
	/** Every codebook of the project, oldest first. */
	readonly books: BookInfo[];
	/** Those one can choose: not of a missing file, and not deleted unless it is mine. */
	readonly offered: BookInfo[];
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
	/** Who says that nothing applies to it, likewise. */
	readonly nothingBy: string[];
	/** My coding of the units a click applies to. */
	private readonly applied: SelectionInfo;
	/** The columns of the side-by-side codebook: me, then the others, then the consensus. */
	readonly columns: Column[];

	/** `unit` is the one to start with, if there is one of that id. */
	constructor(app: AppSession, unit: string | null = null) {
		this.app = app;
		this.info = $derived(app.query({ query: "project" }));
		this.setup = $derived(this.info.setup);
		this.tableFields = $derived(this.setup.show.filter((f) => f.table));
		this.codebook = $derived(app.query({ query: "codebook" }));
		this.books = $derived(app.query({ query: "codebooks" }).books);
		this.offered = $derived(
			this.books.filter((b) => !b.unknown && (!b.deleted || b.id === this.info.my_codebook)),
		);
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
		const codings = $derived.by((): [string, string[]][] => {
			const unit = this.currentUnit;
			const all: [string, string[]][] = Object.entries(unit?.codes ?? {});
			return unit?.consensus ? [...all, [CONSENSUS, unit.consensus.codes]] : all;
		});
		this.appliedBy = $derived.by(() => {
			const by = new Map<string, string[]>();
			for (const [coder, codes] of codings)
				for (const code of codes) by.set(code, [...(by.get(code) ?? []), coder]);
			return by;
		});
		this.nothingBy = $derived(
			codings.filter(([, codes]) => codes.length === 0).map(([coder]) => coder),
		);
		this.applied = $derived(app.query({ query: "selection", units: this.target() }));
		this.columns = $derived.by(() => {
			const consensus = { id: CONSENSUS, name: "Consensus" };
			const me = this.coders.filter((c) => c.id === app.coderId);
			const others = this.coders.filter((c) => c.id !== app.coderId);
			return [...me, ...others, consensus];
		});
		const last = remembered(app.project.projectId);
		this.sideBySideChoice = last.sideBySide;
		this.walk = new Walk(app, () => this.setup, last, unit);
		this.merge = new MergeState(app);
		this.merged = $derived.by(() => {
			const coded = this.merge.stored?.done?.coded ?? [];
			if (coded.length === 0) return [];
			const all = new Set(app.query({ query: "select", view: this.walk.everything }).units);
			return coded.filter((unit) => all.has(unit));
		});
	}

	/** Whether the codebook can show everyone side by side: not what is withheld (SPEC §4.11). */
	get canBeSideBySide(): boolean {
		return this.coders.length > 1 && !this.info.independent;
	}

	/** Whether it does: by default, if it can. */
	get sideBySide(): boolean {
		return this.canBeSideBySide && (this.sideBySideChoice ?? true);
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

	/** The files that units which were added together come from. */
	sourceOf(batch: string): string {
		const sources = this.info.batches.find((b) => b.id === batch)?.import.sources ?? [];
		return sources.map((s) => s.name).join(", ");
	}

	/** The units a screen works on. */
	scope(kind: ScopeKind): Scope {
		if (kind === "view") return { kind, view: this.walk.view };
		if (kind === "units") return { kind, ids: [...this.selection] };
		if (kind === "merged") return { kind: "units", ids: this.merged };
		if (kind === "all") return { kind };
		const current = this.walk.shownUnit;
		return { kind: "units", ids: current ? [current.id] : [] };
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

	/** For each code, whether all, some or none of the target units carry it in my coding. */
	codeStates(): Map<string, "all" | "some"> {
		const { units, codes } = this.applied;
		return new Map(
			Object.entries(codes).map(([code, n]) => [code, n >= units ? "all" : "some"] as const),
		);
	}

	/** Whether nothing applies to the target units, as far as I said. */
	nothing(): Nothing {
		const { units, with_codes, nothing_applies } = this.applied;
		if (nothing_applies > 0) return nothing_applies >= units ? "all" : "some";
		return units > 0 && with_codes >= units ? "coded" : "none";
	}

	/** Adds a code to every target unit, or removes it from all if all have it: one command. */
	toggleCode(code: string): void {
		const units = this.targetOrSay();
		if (units.length === 0) return;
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

	/**
	 * Says that nothing applies to the target units without codes of mine, or takes that back if
	 * I said so of all of them: one command.
	 */
	toggleNothing(): void {
		const units = this.targetOrSay();
		if (units.length === 0) return;
		const { with_codes, nothing_applies } = this.applied;
		const all = nothing_applies > 0 && with_codes + nothing_applies >= this.applied.units;
		this.run(() => {
			const done = this.app.execute({ command: "set_nothing_applies", units, on: !all });
			if (done.affected === 0)
				throw new Error(
					"Nothing applies only where there are no codes of yours: take them off first.",
				);
		});
	}

	/** Shows the units that I should look at again, from the first one (SPEC §4.12). */
	goThroughRecheck(): void {
		this.selection.clear();
		this.walk.showOnly({ kind: "to_recheck" });
	}

	/** Says that my codes are still right on those of these units that are to re-check. */
	sayRight(units: string[]): void {
		const all = new Set(units);
		const right = this.app.query({ query: "recheck" }).units.filter((unit) => all.has(unit));
		if (right.length === 0) return;
		if (!this.run(() => this.app.execute({ command: "set_checked", units: right, on: true })))
			return;
		this.right = {
			units: right,
			revision: this.app.revision,
			target: JSON.stringify(this.target()),
		};
	}

	/**
	 * The units of which I just said so. One can take it back until one changes something else or
	 * goes on to other units.
	 */
	get saidRight(): string[] {
		const { units, revision, target } = this.right;
		const now = revision === this.app.revision && target === JSON.stringify(this.target());
		return now ? units : [];
	}

	takeBackRight(): void {
		const units = this.saidRight;
		this.run(() => this.app.execute({ command: "set_checked", units, on: false }));
	}

	/**
	 * Leaves work or data out for everybody. When units go, one goes on with what is in their
	 * place then.
	 */
	leaveOut(what: Work): void {
		const position = this.walk.shownUnit?.position ?? 0;
		if (!this.run(() => this.app.execute({ command: "leave_out", what }))) return;
		if (what.kind !== "units" && what.kind !== "batch") return;
		const left = new Set(this.app.query({ query: "select", view: this.walk.everything }).units);
		for (const unit of this.selection) if (!left.has(unit)) this.selection.delete(unit);
		const last = (this.walk.result.page?.total ?? 0) - 1;
		this.walk.goToPosition(Math.max(0, Math.min(position, last)));
	}

	/** The target units, or none and an error that says to choose some. */
	private targetOrSay(): string[] {
		const units = this.target();
		if (units.length === 0)
			this.error = "Choose a unit first: click one, or select some with their checkboxes.";
		return units;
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
