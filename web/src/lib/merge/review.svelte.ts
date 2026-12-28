/**
 * What is new in a file, as the merge viewer shows it (web/ARCHITECTURE.md §7.1): one list at a
 * time and one thing of it in full, and what I decide. All of it is asked of the core again after
 * each decision; only the place is kept here.
 */
import type { Incoming, Merged } from "$lib/core";
import type { About } from "$lib/core/types/About";
import type { CommentedOn } from "$lib/core/types/CommentedOn";
import type { Decisions } from "$lib/core/types/Decisions";
import type { IncomingChoice } from "$lib/core/types/IncomingChoice";
import type { MergeDetail } from "$lib/core/types/MergeDetail";
import type { MergeFilter } from "$lib/core/types/MergeFilter";
import type { MergeItem } from "$lib/core/types/MergeItem";
import type { MergeList } from "$lib/core/types/MergeList";
import type { MergeOverview } from "$lib/core/types/MergeOverview";
import type { Which } from "$lib/core/types/Which";
import { entropy, now } from "$lib/session/entropy";
import { type Coders, outcome } from "./words";

const TO_DECIDE: MergeFilter = { show: "to_decide", section: null, by: null };

const same = (a: About | null, b: About) => JSON.stringify(a) === JSON.stringify(b);

export class Review {
	private revision = $state(0);
	/** Which list is shown, and which page of it. */
	filter = $state.raw<MergeFilter>({ show: "everything", section: null, by: null });
	private page = $state(0);
	/** What is shown in full, and where in the list it was when it was chosen. */
	private at = $state.raw<{ about: About | null; index: number }>({ about: null, index: 0 });

	readonly overview: MergeOverview;
	readonly list: MergeList;
	/** Where in the page the one shown in full is; -1 if there is none. */
	readonly index: number;
	readonly item: MergeItem | null;
	readonly detail: MergeDetail | null;
	readonly coders: Coders;
	private freed = false;

	constructor(
		private readonly incoming: Incoming,
		/** `AppSession.changes` of the copy that the file is compared with. */
		readonly comparedWith: number,
		me: string,
		/** Called with everything that is decided so far, whenever that changes. */
		private readonly onDecided: (decisions: Decisions) => void,
		/** The one before, to go on at the same place. */
		before: Review | null = null,
	) {
		this.overview = $derived.by(() => {
			void this.revision;
			return incoming.overview(now());
		});
		this.list = $derived.by(() => {
			void this.revision;
			return incoming.list(this.filter, this.page);
		});
		this.index = $derived.by(() => {
			const { items } = this.list;
			const found = items.findIndex((item) => same(this.at.about, item.about));
			if (found >= 0) return found;
			// It is not in the list any more: what took its place, or else the last one.
			const all = items.flatMap((item, i) => (item.changes.length > 0 ? [i] : []));
			return all.find((i) => i >= this.at.index) ?? all.at(-1) ?? -1;
		});
		this.item = $derived(this.list.items[this.index] ?? null);
		this.detail = $derived.by(() => {
			void this.revision;
			return this.item && incoming.detail(this.item.about);
		});
		this.coders = {
			me,
			name: (id) => this.overview.coders.find((c) => c.id === id)?.name ?? id,
		};
		if (before) {
			this.filter = before.filter;
			this.page = before.page;
			this.at = before.at;
		} else if (this.overview.all.ask > 0) this.filter = TO_DECIDE;
	}

	/** Shows another list, from its start. */
	show(filter: MergeFilter): void {
		this.filter = filter;
		this.page = 0;
		this.at = { about: null, index: 0 };
	}

	/** Shows one of the page in full. */
	choose(index: number): void {
		const item = this.list.items[index];
		if (item && item.changes.length > 0) this.at = { about: item.about, index };
	}

	/** Shows another page, from its start or, going backwards one by one, its end. */
	turn(step: number, atEnd = false): void {
		const page = this.list.page + step;
		if (page < 0 || page >= this.list.pages) return;
		this.page = page;
		this.at = { about: null, index: atEnd ? this.list.items.length : 0 };
	}

	/** The next or previous one, also on another page. */
	move(step: 1 | -1): void {
		const { items } = this.list;
		let index = this.index + step;
		// What only shows where others are is passed over.
		while (items[index]?.changes.length === 0) index += step;
		if (items[index]) this.choose(index);
		else this.turn(step, step < 0);
	}

	/** Goes to the next one that has to be decided, from the start again after the last. */
	nextOpen(): void {
		if (this.overview.all.open === 0) return;
		const { filter, index, list } = this;
		const goesOn = filter.show === "to_decide" && filter.section === null && filter.by === null;
		if (!goesOn) this.show(TO_DECIDE);
		const from = goesOn ? { page: list.page, index: index + 1 } : { page: 0, index: 0 };
		// Once around, and the page one is on twice: before and after the one shown.
		for (let turned = 0; turned <= this.list.pages; turned++) {
			const page = (from.page + turned) % this.list.pages;
			const { items } = this.incoming.list(TO_DECIDE, page);
			const start = turned === 0 ? from.index : 0;
			const found = items.findIndex((item, i) => i >= start && outcome(item) === "open");
			const about = items[found]?.about;
			if (!about) continue;
			this.page = page;
			this.at = { about, index: found };
			return;
		}
	}

	private decided(): void {
		// Whatever becomes of the list, one stays at the same place in it.
		if (this.item) this.at = { about: this.item.about, index: this.index };
		this.revision += 1;
		this.onDecided(this.incoming.decisions());
	}

	private put(which: Which[], choice: IncomingChoice | null): void {
		if (which.length === 0 || this.freed) return;
		this.incoming.decide(which, choice);
		this.decided();
	}

	/** Decides about one change. */
	decide(change: About, choice: IncomingChoice): void {
		this.put([{ which: "one", change }], choice);
	}

	/** Takes in or leaves out everything that is new about one thing. */
	decideItem(item: MergeItem, choice: "take" | "leave"): void {
		const changes = item.changes.filter((c) => c.fate.fate !== "shown");
		this.put(
			changes.map(({ change }) => ({ which: "one", change })),
			{ choice },
		);
	}

	/** Whether all of the list can be decided at once (SPEC §3.9). */
	get forAll(): boolean {
		const { show } = this.filter;
		return this.list.total > 0 && (show === "everything" || show === "to_decide");
	}

	/** Takes in or leaves out all of the list. What has to be decided is only in its own list. */
	decideAll(choice: "take" | "leave"): void {
		const { show, section, by } = this.filter;
		this.put([{ which: "all", section, by, asked: show === "to_decide" }], { choice });
	}

	/** Says something about a unit, code or group; an empty text takes it back. */
	note(on: CommentedOn, text: string): void {
		// The field can lose the focus because it goes away.
		if (this.freed) return;
		this.incoming.note(on, text);
		this.decided();
	}

	/** The project that comes out. */
	accept(): Merged {
		return this.incoming.accept(now(), entropy());
	}

	/** Lets go of the file. Nothing can be asked any more then. */
	free(): void {
		this.freed = true;
		this.incoming.free();
	}
}
