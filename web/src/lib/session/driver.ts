/**
 * The sync driver (web/ARCHITECTURE.md §5): keeps a core session and the project folder
 * in step. It only does I/O and timing; what to write is the core's decision
 * (`savePlan`), and it can write nothing but the current coder's file (`SessionStore`).
 */
import { CoreFatalError, type Session } from "$lib/core";
import type { SaveBlock } from "$lib/core/types/SaveBlock";
import type { SessionStore } from "$lib/storage/store";

/** The four timing constants of §5.2, and the thresholds of §5.5. */
export const TIMING = {
	/** Cycle period while the tab is visible. */
	cycleMs: 5_000,
	/** Save this long after the last command… */
	saveDelayMs: 2_000,
	/** …but no later than this after the first unsaved one. */
	saveMaxDelayMs: 10_000,
	/** Re-read every file at least this often (coarse modification times). */
	rereadMs: 60_000,
	/** "Not saved" after this many failed writes in a row… */
	notSavedAfterFailures: 3,
	/** …or after failing for this long. */
	notSavedAfterMs: 15_000,
} as const;

/** What the top bar shows (SPEC §3.3). */
export type SaveStatus = "saved" | "saving" | "unsaved" | "not_saved" | "blocked";

export interface DriverState {
	status: SaveStatus;
	/** Why saving is blocked, when it is. */
	blocked: SaveBlock | null;
	/** The error name of the last failed write, while writes fail. */
	writeError: string | null;
	/** The folder can no longer be written: the browser withdrew permission. */
	permissionLost: boolean;
	/** The session revision after the last cycle. */
	revision: number;
}

export interface Timers {
	now(): number;
	setTimeout(fn: () => void, ms: number): unknown;
	clearTimeout(handle: unknown): void;
}

const realTimers: Timers = {
	now: () => Date.now(),
	setTimeout: (fn, ms) => setTimeout(fn, ms),
	clearTimeout: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
};

interface Known {
	size: number;
	modified: number;
	readAt: number;
}

const PERMISSION_ERRORS = new Set(["NotAllowedError", "SecurityError"]);

function errorName(e: unknown): string {
	return e instanceof Error ? e.name || "Error" : "Error";
}

export class Driver {
	private readonly known = new Map<string, Known>();
	private readonly missing = new Map<string, number>();
	private running: Promise<void> | null = null;
	private rerun = false;
	private cycleTimer: unknown = null;
	private saveTimer: unknown = null;
	private active = false;
	private dead = false;
	private firstUnsavedAt: number | null = null;
	private failures = 0;
	private failingSince: number | null = null;
	private writeError: string | null = null;
	private permissionLost = false;
	private saving = false;

	constructor(
		private readonly session: Session,
		private readonly store: SessionStore,
		private readonly onChange: (state: DriverState) => void,
		private readonly timers: Timers = realTimers,
	) {}

	/** Runs a cycle now and then every `cycleMs`. */
	start(): void {
		this.active = true;
		this.schedule(0);
	}

	/** Stops the timers (tab hidden, project closed). Commands still schedule a save. */
	pause(): void {
		this.active = false;
		this.timers.clearTimeout(this.cycleTimer);
		this.cycleTimer = null;
	}

	/** The core trapped: never touch the folder again. */
	kill(): void {
		this.dead = true;
		this.pause();
		this.timers.clearTimeout(this.saveTimer);
	}

	/** A command changed the current coder's document. */
	commandDone(): void {
		const now = this.timers.now();
		this.firstUnsavedAt ??= now;
		this.timers.clearTimeout(this.saveTimer);
		const latest = this.firstUnsavedAt + TIMING.saveMaxDelayMs - now;
		this.saveTimer = this.timers.setTimeout(
			() => void this.cycle(),
			Math.max(0, Math.min(TIMING.saveDelayMs, latest)),
		);
		this.emit();
	}

	/** Runs a cycle now (tab shown or focused, or about to be hidden). */
	flush(): Promise<void> {
		return this.cycle();
	}

	private schedule(ms: number): void {
		this.timers.clearTimeout(this.cycleTimer);
		this.cycleTimer = this.timers.setTimeout(async () => {
			await this.cycle();
			if (this.active) this.schedule(TIMING.cycleMs);
		}, ms);
	}

	/** One cycle (§5.1). Never overlaps itself: a call during a cycle runs another after it. */
	cycle(): Promise<void> {
		if (this.dead) return Promise.resolve();
		if (this.running) {
			this.rerun = true;
			return this.running;
		}
		this.running = (async () => {
			try {
				do {
					this.rerun = false;
					await this.once();
				} while (this.rerun && !this.dead);
			} catch (e) {
				if (e instanceof CoreFatalError) this.kill();
				else throw e;
			} finally {
				this.running = null;
				this.emit();
			}
		})();
		return this.running;
	}

	private async once(): Promise<void> {
		const own = this.session.ownFileName();
		let entries: Awaited<ReturnType<SessionStore["listCoderFiles"]>>;
		try {
			entries = await this.store.listCoderFiles();
			this.permissionLost = false;
		} catch (e) {
			this.permissionLost = PERMISSION_ERRORS.has(errorName(e));
			this.writeError ??= errorName(e);
			return;
		}
		const writeIntended = this.session.savePlan().write;
		const now = this.timers.now();
		for (const e of entries) {
			this.missing.delete(e.name);
			const prev = this.known.get(e.name);
			const changed = !prev || prev.size !== e.size || prev.modified !== e.modified;
			const stale = prev !== undefined && now - prev.readAt >= TIMING.rereadMs;
			if (!changed && !stale && !(e.name === own && writeIntended)) continue;
			try {
				const bytes = await this.store.readCoderFile(e.name);
				this.session.putFile(e.name, bytes, this.timers.now());
				this.known.set(e.name, { size: e.size, modified: e.modified, readAt: now });
			} catch (err) {
				if (err instanceof CoreFatalError) throw err;
				// Not recorded as known, so it is read again next cycle.
				this.session.fileUnreadable(e.name, errorName(err));
				this.known.delete(e.name);
			}
		}
		// A file is gone only after two listings in a row without it, which tolerates
		// tools that replace a file by deleting and re-creating it.
		const listed = new Set(entries.map((e) => e.name));
		for (const name of [...this.known.keys(), ...this.missing.keys()]) {
			if (listed.has(name)) continue;
			const count = (this.missing.get(name) ?? 0) + 1;
			if (count >= 2) {
				this.session.fileGone(name);
				this.known.delete(name);
				this.missing.delete(name);
			} else {
				this.missing.set(name, count);
			}
		}

		const plan = this.session.savePlan();
		if (!plan.write || own === undefined) {
			if (plan.blocked === null && !plan.write) this.clearFailures();
			return;
		}
		const bytes = this.session.ownFileBytes();
		this.saving = true;
		this.emit();
		try {
			await this.store.writeOwn(bytes);
			this.session.putFile(own, bytes, this.timers.now());
			this.clearFailures();
		} catch (err) {
			if (err instanceof CoreFatalError) throw err;
			this.failures += 1;
			this.failingSince ??= this.timers.now();
			this.writeError = errorName(err);
			this.permissionLost = PERMISSION_ERRORS.has(this.writeError);
		} finally {
			this.saving = false;
		}
	}

	private clearFailures(): void {
		this.failures = 0;
		this.failingSince = null;
		this.writeError = null;
		this.firstUnsavedAt = null;
		this.permissionLost = false;
	}

	state(): DriverState {
		const plan = this.session.savePlan();
		const failingLong =
			this.failures >= TIMING.notSavedAfterFailures ||
			(this.failingSince !== null &&
				this.timers.now() - this.failingSince >= TIMING.notSavedAfterMs);
		let status: SaveStatus;
		if (plan.blocked !== null && plan.blocked !== "no_identity") status = "blocked";
		else if (this.permissionLost || failingLong) status = "not_saved";
		else if (this.saving) status = "saving";
		else if (plan.write || this.failures > 0) status = "unsaved";
		else status = "saved";
		return {
			status,
			blocked: plan.blocked,
			writeError: this.writeError,
			permissionLost: this.permissionLost,
			revision: this.session.revision(),
		};
	}

	private emit(): void {
		if (this.dead) return;
		try {
			this.onChange(this.state());
		} catch (e) {
			if (!(e instanceof CoreFatalError)) throw e;
			this.kill();
		}
	}
}
