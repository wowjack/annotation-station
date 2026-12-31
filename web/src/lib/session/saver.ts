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
	/** What was said last. */
	state: SaveState = { status: "saved", error: null };
	/** What the file holds is not what it should. */
	private unsaved = false;
	/** When the first and the last change came that no write was tried with yet. */
	private changes: { first: number; last: number } | null = null;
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
		this.unsaved = true;
		this.changes = { first: this.changes?.first ?? now, last: now };
		this.saveSoon();
		this.tell();
	}

	/** Resolves when everything is saved, or could not be. */
	async flush(): Promise<void> {
		while (!this.stopped && (this.writing !== null || this.unsaved)) {
			// What changed during a write that failed was not tried yet.
			if (!(await this.save()) && this.changes === null) return;
		}
	}

	/** Writes nothing more. */
	stop(): void {
		this.stopped = true;
		clearTimeout(this.timer);
	}

	private saveAt(time: number): void {
		clearTimeout(this.timer);
		const ms = Math.max(0, time - Date.now());
		if (!this.stopped) this.timer = setTimeout(() => void this.save(), ms);
	}

	/** Saves once the changes stop, or go on for too long. */
	private saveSoon(): void {
		if (this.changes === null) return;
		const { first, last } = this.changes;
		this.saveAt(Math.min(last + TIMING.delayMs, first + TIMING.maxDelayMs));
	}

	/** Writes once, or waits for the write under way. Resolves to whether that worked. */
	private save(): Promise<boolean> {
		this.writing ??= this.writeOnce().finally(() => {
			this.writing = null;
		});
		return this.writing;
	}

	private async writeOnce(): Promise<boolean> {
		clearTimeout(this.timer);
		// What changes from here on is for the next write.
		this.unsaved = false;
		this.changes = null;
		try {
			const written = this.write();
			this.tell("saving");
			await written;
			this.error = null;
		} catch (e) {
			this.error = messageOf(e);
			this.unsaved = true;
			this.saveAt(Date.now() + TIMING.retryMs);
		}
		this.saveSoon();
		this.tell();
		return this.error === null;
	}

	private tell(status: SaveStatus = this.unsaved ? "unsaved" : "saved"): void {
		if (this.stopped) return;
		this.state = { status: this.error === null ? status : "not_saved", error: this.error };
		this.onChange(this.state);
	}
}
