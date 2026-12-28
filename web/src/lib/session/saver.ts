/**
 * Saves a file after every change to it (web/ARCHITECTURE.md §5.2): my coder file, or what I
 * decide about a merge. It can write nothing else: all it is given is a function that writes
 * that file as it is at that moment.
 */
import { messageOf } from "$lib/errors";

export const TIMING = {
	/** Saved this long after the last change… */
	delayMs: 500,
	/** …but no later than this after the first one that is not saved. */
	maxDelayMs: 2_000,
	/** Tried again this long after a failure. */
	retryMs: 5_000,
} as const;

/** What the top bar shows (SPEC §3.3). */
export type SaveStatus = "saved" | "unsaved" | "saving" | "not_saved";

export interface SaveState {
	status: SaveStatus;
	/** Why the file could not be written, until it is. */
	error: string | null;
}

export class Saver {
	private unsavedSince: number | null = null;
	private writing: Promise<boolean> | null = null;
	private error: string | null = null;
	private timer: ReturnType<typeof setTimeout> | undefined;
	private stopped = false;

	constructor(
		/** Must take what it writes before it waits for anything. */
		private readonly write: () => Promise<void>,
		private readonly onChange: (state: SaveState) => void,
	) {}

	/** The file has changed: saves it soon. */
	changed(): void {
		const now = Date.now();
		this.unsavedSince ??= now;
		this.saveIn(Math.min(TIMING.delayMs, this.unsavedSince + TIMING.maxDelayMs - now));
		this.tell();
	}

	/** Resolves when everything is saved, or could not be. */
	async flush(): Promise<void> {
		while (!this.stopped && (this.writing !== null || this.unsavedSince !== null)) {
			this.writing ??= this.save().finally(() => {
				this.writing = null;
			});
			if (!(await this.writing)) return;
		}
	}

	/** Writes nothing more. */
	stop(): void {
		this.stopped = true;
		clearTimeout(this.timer);
	}

	private saveIn(ms: number): void {
		clearTimeout(this.timer);
		if (!this.stopped) this.timer = setTimeout(() => void this.flush(), Math.max(0, ms));
	}

	/** Writes once. Resolves to whether that worked. */
	private async save(): Promise<boolean> {
		clearTimeout(this.timer);
		const since = this.unsavedSince;
		// What changes from here on is for the next write.
		this.unsavedSince = null;
		try {
			const written = this.write();
			this.tell("saving");
			await written;
			this.error = null;
		} catch (e) {
			this.error = messageOf(e);
			this.unsavedSince = since;
			this.saveIn(TIMING.retryMs);
		}
		this.tell();
		return this.error === null;
	}

	private tell(status: SaveStatus = this.unsavedSince === null ? "saved" : "unsaved"): void {
		if (this.stopped) return;
		this.onChange({ status: this.error === null ? status : "not_saved", error: this.error });
	}
}
