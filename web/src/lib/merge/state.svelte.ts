/**
 * The merge of whoever is at work (web/ARCHITECTURE.md §7.1): the file they are taking in, what
 * they decided about it, and what came of it. Made once per open project.
 */
import { type ProjectFile, unpackBundle } from "$lib/core";
import type { Decisions } from "$lib/core/types";
import { messageOf } from "$lib/errors";
import type { AppSession } from "$lib/session/app-session.svelte";
import { recordDownloaded } from "$lib/session/downloads";
import { type Earlier, listEarlier } from "$lib/session/earlier";
import { ReplacedLater, readFile, type ToMerge } from "$lib/session/projects";
import type { Saver, SaveState } from "$lib/session/saver";
import { coderOfPath } from "$lib/storage/project-store";
import type { Replaced } from "$lib/workspace/start";
import { Review } from "./review.svelte";
import { MergeStore, type StoredMerge } from "./stored";

/** A file in which there was nothing to merge. */
export interface NothingNew {
	file: string;
	/** Who made it, by name, if it says so. */
	from: string | null;
	/** How many changes of my copy it does not have. */
	unseen: number;
}

const NOTHING: Decisions = { acts: [], notes: [] };

const says = (file: string, { overview, coders }: Review): NothingNew => ({
	file,
	from: overview.by && coders.name(overview.by),
	unseen: overview.unseen,
});

const sameBytes = (a: Uint8Array, b: Uint8Array) =>
	a.length === b.length && a.every((byte, i) => byte === b[i]);

export class MergeState {
	/** What is kept in this browser: the merge I am at, or the last one. */
	stored = $state.raw<StoredMerge | null>(null);
	/** What is new in its file, while there is anything to decide. */
	review = $state.raw<Review | null>(null);
	/** What there was to say about the last file, if nothing was new in it. */
	nothingNew = $state.raw<NothingNew | null>(null);
	/** A file that was chosen while another one is not finished. */
	waiting = $state.raw<ToMerge | null>(null);
	/** The project as it was before the last merges. */
	earlier = $state.raw<Earlier[]>([]);
	error = $state<string | null>(null);
	/** What is being done that nothing may interrupt. It stays once the project was replaced. */
	busy = $state<string | null>(null);
	/** Whether what I decided is stored. */
	save = $state.raw<SaveState>({ status: "saved", error: null });

	private readonly store: MergeStore;
	private readonly saver: Saver;
	/** Resolves when what was begun last is over: only one thing is done at a time. */
	private last: Promise<void> = Promise.resolve();
	/** The project is closed: there is nothing to compare with any more. */
	private ended = false;
	/** What is kept of a merge is damaged. All one can do is to forget it, or to begin another. */
	unreadable = $state(false);

	constructor(private readonly app: AppSession) {
		this.store = new MergeStore(app.project.projectId, app.coderId);
		this.saver = app.saves(
			async () => {
				if (this.stored) await this.store.save(this.stored);
			},
			(state) => {
				this.save = state;
			},
		);
		// If that fails, it is said once somebody wants to know (`look`).
		void this.next(() => this.load().catch(() => {}));
	}

	private async load(): Promise<void> {
		this.unreadable = true;
		this.stored = await this.store.load();
		this.unreadable = false;
	}

	/** Whether I began a merge and have not finished it. */
	get unfinished(): boolean {
		return this.stored !== null && this.stored.done === null;
	}

	/**
	 * Runs something after what was begun before, showing what goes wrong instead of throwing it.
	 * What comes while the project is being replaced, such as a file that is dropped, does not count.
	 */
	private next(work: () => Promise<void>): Promise<void> {
		if (this.busy !== null) return this.last;
		this.last = this.last.then(async () => {
			if (this.ended) return;
			try {
				await work();
			} catch (e) {
				this.error = messageOf(e);
			}
		});
		return this.last;
	}

	/** For when the panel opens: compares the file with my copy as it is now. */
	look(): Promise<void> {
		return this.next(async () => {
			this.earlier = await listEarlier(this.app.project.projectId);
			if (this.unreadable) await this.load();
			const { stored } = this;
			if (stored === null || this.review?.comparedWith === this.app.changes) return;
			const zip = await this.store.file();
			if (this.ended) return;
			const review = this.compare(zip, stored.decisions, this.review);
			if (review.overview.all.changes > 0) {
				this.replaceReview(review);
				// It was merged, but that was undone.
				if (stored.done !== null) this.keep({ ...stored, done: null });
				return;
			}
			const nothing = says(stored.file, review);
			this.replaceReview(null);
			review.free();
			if (stored.done !== null) return;
			// My copy has come to say the same meanwhile.
			this.nothingNew = nothing;
			this.stored = null;
			await this.store.discard();
		});
	}

	private compare(zip: Uint8Array, decisions: Decisions, before: Review | null): Review {
		const { app } = this;
		const incoming = app.project.session.incoming(zip, decisions);
		const decided = (decisions: Decisions) => {
			if (this.stored) this.keep({ ...this.stored, decisions });
		};
		return new Review(incoming, app.changes, app.coderId, decided, before);
	}

	private replaceReview(review: Review | null): void {
		const before = this.review;
		this.review = review;
		before?.free();
	}

	private keep(merge: StoredMerge): void {
		this.stored = merge;
		this.saver.changed();
	}

	/** For when the panel closes: what was said about a file that is not kept is over. */
	leave(): void {
		this.error = null;
		this.nothingNew = null;
	}

	/** Takes up a file, unless another one is not finished: that has to be confirmed first. */
	choose(chosen: File | ToMerge): Promise<void> {
		return this.next(async () => {
			this.leave();
			const file = chosen instanceof File ? await readFile(chosen) : chosen;
			const begun = this.unfinished ? await this.store.file().catch(() => null) : null;
			if (begun !== null && sameBytes(begun, file.zip)) return;
			if (this.ended) return;
			const review = this.compare(file.zip, NOTHING, null);
			if (this.unfinished && review.overview.all.changes > 0) {
				this.waiting = file;
				review.free();
			} else await this.take(file, review);
		});
	}

	/** Takes up the file that was waiting, and forgets the one before. */
	chooseWaiting(): Promise<void> {
		const file = this.waiting;
		this.waiting = null;
		return this.next(async () => {
			this.leave();
			// My copy can have come to say the same while the file was waiting.
			if (file !== null) await this.take(file, this.compare(file.zip, NOTHING, null));
		});
	}

	/** Begins with a file in the place of the one before, unless there is nothing new in it. */
	private async take(file: ToMerge, review: Review): Promise<void> {
		try {
			if (review.overview.all.changes === 0) {
				this.nothingNew = says(file.name, review);
				return;
			}
			// Nothing about the file before may be written after this.
			await this.saver.flush();
			if (this.ended) return;
			this.stored = await this.store.begin(file);
			this.unreadable = false;
			if (!this.ended) this.replaceReview(review);
		} finally {
			if (this.review !== review) review.free();
		}
	}

	/** Forgets the file and what was decided about it. */
	discard(): Promise<void> {
		return this.next(async () => {
			this.leave();
			await this.saver.flush();
			this.replaceReview(null);
			this.stored = null;
			await this.store.discard();
			this.unreadable = false;
		});
	}

	/**
	 * Merges: my project is replaced by what comes out. Resolves to it, and this session is over
	 * then, as it is if this fails with `ReplacedLater`. If it resolves to `null`, nothing has
	 * changed and `error` says why.
	 */
	finish(): Promise<Replaced | null> {
		return this.replace("Merging…", async () => {
			const { app, review, stored } = this;
			if (!review || !stored) throw new Error("There is nothing to merge.");
			if (app.changes !== review.comparedWith)
				throw new Error("The project has changed since the file was compared with it.");
			const theirs = unpackBundle(await this.store.file());
			const { by, all } = review.overview;
			const from = by && by !== app.coderId ? review.coders.name(by) : null;
			const { files, coded } = review.accept();
			const { project, kept } = await app.replace(files, { what: "merge", file: stored.file });
			// What follows is only for what there is to say about it afterwards.
			const taken = all.changes - all.left_out;
			const done = { kept, from, taken, left_out: all.left_out, coded };
			await Promise.allSettled([
				this.store.save({ ...stored, done }),
				recordDownloaded(project.projectId, alike(files, theirs)),
			]);
			return { project };
		});
	}

	/** Puts the project back to an earlier state. Resolves like `finish`. */
	returnTo(at: number): Promise<Replaced | null> {
		return this.replace("Going back…", () => this.app.returnTo(at));
	}

	/**
	 * Runs what puts other files in the place of my project's, once nothing else is being done here.
	 * Resolves like `finish`.
	 */
	async replace(what: string, work: () => Promise<Replaced>): Promise<Replaced | null> {
		if (this.busy !== null) return null;
		this.busy = what;
		await this.last;
		this.leave();
		try {
			return await work();
		} catch (e) {
			// The project is closed. Whoever shows it has to know.
			if (e instanceof ReplacedLater) throw e;
			this.error = messageOf(e);
			// Otherwise this session is over: nothing can be done here until another screen comes.
			this.busy = null;
			return null;
		}
	}

	/** Lets go of the file, once the workspace is closed. */
	end(): void {
		this.ended = true;
		this.replaceReview(null);
	}
}

/**
 * Those files that are the same in both: whoever sent them has them too. There are none if units
 * are missing there: whoever added those has done something that is not in their coder file.
 */
function alike(files: ProjectFile[], others: ProjectFile[]): ProjectFile[] {
	const same = files.filter((f) =>
		others.some((o) => o.path === f.path && sameBytes(o.bytes, f.bytes)),
	);
	const units = files.filter((f) => coderOfPath(f.path) === null);
	return units.every((f) => same.includes(f)) ? same : [];
}
