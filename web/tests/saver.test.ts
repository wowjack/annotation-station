import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Saver, type SaveState, TIMING } from "$lib/session/saver";

beforeEach(() => {
	vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

/** A saver of a value that changes, and what was written and said. */
function setup() {
	const it = {
		value: 0,
		written: [] as number[],
		states: [] as SaveState[],
		/** Fails every write with this, if set. */
		problem: null as Error | null,
		/** How long a write takes. */
		takes: 0,
		/** How many writes there were, whatever became of them. */
		tries: 0,
	};
	const saver = new Saver(
		async () => {
			const value = it.value;
			it.tries += 1;
			if (it.takes > 0) await new Promise((done) => setTimeout(done, it.takes));
			if (it.problem) throw it.problem;
			it.written.push(value);
		},
		(state) => it.states.push(state),
	);
	const change = () => {
		it.value += 1;
		saver.changed();
	};
	const status = () => it.states.at(-1)?.status;
	return Object.assign(it, { saver, change, status });
}

describe("Saver", () => {
	it("saves shortly after the last change, once", async () => {
		const s = setup();
		s.change();
		expect(s.status()).toBe("unsaved");
		await vi.advanceTimersByTimeAsync(TIMING.delayMs - 1);
		s.change();
		await vi.advanceTimersByTimeAsync(TIMING.delayMs - 1);
		expect(s.written).toEqual([]);
		await vi.advanceTimersByTimeAsync(1);
		expect(s.written).toEqual([2]);
		expect(s.states.map((x) => x.status)).toEqual(["unsaved", "unsaved", "saving", "saved"]);
		await vi.advanceTimersByTimeAsync(60_000);
		expect(s.written).toEqual([2]);
	});

	it("does not wait for the changes to stop", async () => {
		const s = setup();
		const step = TIMING.delayMs / 2;
		for (let waited = 0; waited < TIMING.maxDelayMs; waited += step) {
			s.change();
			await vi.advanceTimersByTimeAsync(step);
		}
		expect(s.written).toHaveLength(1);
	});

	it("saves at once when asked, and waits for a write under way", async () => {
		const s = setup();
		await s.saver.flush();
		expect(s.written).toEqual([]);
		s.takes = 100;
		s.change();
		const first = s.saver.flush();
		// This change comes too late for the first write.
		s.change();
		expect(s.status()).toBe("unsaved");
		const second = s.saver.flush();
		await vi.advanceTimersByTimeAsync(200);
		await Promise.all([first, second]);
		expect(s.written).toEqual([1, 2]);
		expect(s.status()).toBe("saved");
	});

	it("says at once that a write failed, and tries again until it works", async () => {
		const s = setup();
		s.problem = new Error("The quota has been exceeded.");
		s.change();
		await s.saver.flush();
		expect(s.states.at(-1)).toEqual({ status: "not_saved", error: "The quota has been exceeded." });
		await vi.advanceTimersByTimeAsync(TIMING.retryMs);
		expect(s.status()).toBe("not_saved");
		// It stays said until a write works.
		expect(s.states.slice(-2).map((x) => x.status)).toEqual(["not_saved", "not_saved"]);
		s.problem = null;
		await vi.advanceTimersByTimeAsync(TIMING.retryMs);
		expect(s.written).toEqual([1]);
		expect(s.states.at(-1)).toEqual({ status: "saved", error: null });
	});

	it("does not write at every change while writing fails", async () => {
		const s = setup();
		s.problem = new Error("no");
		s.change();
		// Long after the first change that is not saved.
		await vi.advanceTimersByTimeAsync(TIMING.maxDelayMs + 3 * TIMING.retryMs);
		s.tries = 0;
		// Someone types on for a while, a key every tenth of a second.
		for (let waited = 0; waited < 10_000; waited += 100) {
			s.change();
			await vi.advanceTimersByTimeAsync(100);
		}
		expect(s.tries).toBeGreaterThanOrEqual(10_000 / TIMING.maxDelayMs - 1);
		expect(s.tries).toBeLessThanOrEqual(10_000 / TIMING.maxDelayMs + 1);
		s.problem = null;
		// The last key may just have been tried.
		await vi.advanceTimersByTimeAsync(TIMING.retryMs);
		expect(s.written).toEqual([101]);
		expect(s.status()).toBe("saved");
	});

	it("tries what changed during a write that fails soon, not only after a while", async () => {
		const s = setup();
		s.takes = 1_000;
		s.problem = new Error("no");
		s.change();
		await vi.advanceTimersByTimeAsync(TIMING.delayMs + 900);
		expect(s.tries).toBe(1);
		s.change();
		await vi.advanceTimersByTimeAsync(100);
		expect(s.status()).toBe("not_saved");
		s.problem = null;
		await vi.advanceTimersByTimeAsync(TIMING.delayMs + s.takes);
		expect(s.written).toEqual([2]);
	});

	it("tries what changed during a write that fails before it says that all was tried", async () => {
		const s = setup();
		s.takes = 100;
		s.problem = new Error("no");
		s.change();
		const flushed = s.saver.flush();
		await vi.advanceTimersByTimeAsync(50);
		s.change();
		await vi.advanceTimersByTimeAsync(50);
		s.problem = null;
		await vi.advanceTimersByTimeAsync(100);
		await flushed;
		expect(s.written).toEqual([2]);
		expect(s.status()).toBe("saved");
	});

	it("waits after a slow write, too, for the changes to stop", async () => {
		const s = setup();
		s.takes = 1_000;
		s.change();
		await vi.advanceTimersByTimeAsync(TIMING.delayMs + 700);
		s.change();
		// The first write ends, and the second begins half a second after the last change.
		await vi.advanceTimersByTimeAsync(400);
		expect(s.written).toEqual([1]);
		expect(s.tries).toBe(1);
		expect(s.status()).toBe("unsaved");
		s.change();
		await vi.advanceTimersByTimeAsync(TIMING.delayMs - 1);
		expect(s.tries).toBe(1);
		await vi.advanceTimersByTimeAsync(1 + s.takes);
		expect(s.written).toEqual([1, 3]);
	});

	it("understands whatever a write fails with", async () => {
		for (const [thrown, said] of [
			["no reason", "no reason"],
			[new DOMException("", "QuotaExceededError"), "QuotaExceededError"],
		] as const) {
			const states: SaveState[] = [];
			const saver = new Saver(
				() => {
					// Before it returns a promise.
					throw thrown;
				},
				(state) => states.push(state),
			);
			saver.changed();
			await saver.flush();
			expect(states.at(-1)).toEqual({ status: "not_saved", error: said });
			saver.stop();
		}
	});

	it("tries again as soon as something changes", async () => {
		const s = setup();
		s.problem = new Error("no");
		s.change();
		await s.saver.flush();
		s.problem = null;
		s.change();
		await vi.advanceTimersByTimeAsync(TIMING.delayMs);
		expect(s.written).toEqual([2]);
	});

	it("writes and says nothing once stopped", async () => {
		const s = setup();
		s.change();
		s.saver.stop();
		const said = s.states.length;
		await s.saver.flush();
		s.change();
		await vi.advanceTimersByTimeAsync(60_000);
		expect(s.written).toEqual([]);
		expect(s.states).toHaveLength(said);
	});

	it("does not try again after a write that failed because the core stopped", async () => {
		const s = setup();
		s.change();
		s.problem = new Error("stopped");
		s.takes = 10;
		const flushed = s.saver.flush();
		s.saver.stop();
		await vi.advanceTimersByTimeAsync(10);
		await flushed;
		s.problem = null;
		await vi.advanceTimersByTimeAsync(60_000);
		expect(s.written).toEqual([]);
	});
});
