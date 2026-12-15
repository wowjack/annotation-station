import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { CoreFatalError, ImportJob, Session } from "$lib/core";
import { Driver, type DriverState, TIMING } from "$lib/session/driver";
import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
import { narrow, type SessionStore } from "$lib/storage/store";
import { FakeDir } from "./fake-fs";
import { bytes, entropy, loadCore, text } from "./wasm";

beforeAll(loadCore);
beforeEach(() => {
	vi.useFakeTimers();
	vi.setSystemTime(1_800_000_000_000);
});
afterEach(() => vi.useRealTimers());

const t = () => Date.now();

/** A project folder with its two project files written. */
function project(): { root: FakeDir; files: { project: Uint8Array; units: Uint8Array } } {
	const job = new ImportJob();
	job.addFile("a.csv", bytes("text\none\ntwo\n"), 1);
	const setup = job.preview("long-table", {}).default_setup;
	const created = job.createProject("long-table", {}, "Study", setup, t(), entropy(9));
	const root = new FakeDir();
	for (const f of created) root.put(f.path, f.bytes);
	const get = (p: string) => created.find((f) => f.path === p)?.bytes ?? new Uint8Array();
	return { root, files: { project: get("project.json"), units: get("data/units.json") } };
}

/** A coder's session on the folder, as of now. */
function coder(
	files: { project: Uint8Array; units: Uint8Array },
	name: string,
	seed: number,
): Session {
	const s = Session.open(files.project, files.units);
	s.setIdentity({ kind: "new", name }, t(), entropy(seed));
	return s;
}

/** A store that counts reads. */
function counting(store: SessionStore): SessionStore & { reads: string[] } {
	const reads: string[] = [];
	return {
		reads,
		listCoderFiles: () => store.listCoderFiles(),
		readCoderFile: (name) => {
			reads.push(name);
			return store.readCoderFile(name);
		},
		writeOwn: (b) => store.writeOwn(b),
	};
}

function setup() {
	const { root, files } = project();
	const me = coder(files, "Alex", 1);
	const own = me.ownFileName() ?? "";
	const store = counting(
		narrow(new DirectoryHandleStore(root.asHandle(), "folder"), own.replace(/\.json$/, "")),
	);
	const states: DriverState[] = [];
	const driver = new Driver(me, store, (s) => states.push(s));
	const last = () => states[states.length - 1];
	return { root, files, me, own, store, driver, states, last };
}

describe("the sync driver", () => {
	it("writes a new coder's file on the first cycle", async () => {
		const { root, own, driver, last } = setup();
		await driver.cycle();
		expect(root.file(`coders/${own}`)).toBeDefined();
		expect(last()?.status).toBe("saved");
	});

	it("reads new and changed files, and leaves unchanged ones alone for 60 s", async () => {
		const { root, files, me, store, driver } = setup();
		await driver.cycle();
		const bo = coder(files, "Bo", 2);
		root.put(`coders/${bo.ownFileName()}`, bo.ownFileBytes());
		await driver.cycle();
		expect(me.query({ query: "project" }).coders.map((c) => c.name)).toEqual(["Alex", "Bo"]);
		const reads = store.reads.length;
		await driver.cycle();
		expect(store.reads.length).toBe(reads);
		bo.execute({ command: "set_name", name: "Bo B." }, t(), entropy(3));
		root.put(`coders/${bo.ownFileName()}`, bo.ownFileBytes());
		await driver.cycle();
		expect(me.query({ query: "project" }).coders.map((c) => c.name)).toEqual(["Alex", "Bo B."]);
		const settled = store.reads.length;
		vi.setSystemTime(t() + TIMING.rereadMs);
		await driver.cycle();
		expect(store.reads.length).toBeGreaterThan(settled);
	});

	it("drops a file only after two listings without it", async () => {
		const { root, files, me, driver } = setup();
		const bo = coder(files, "Bo", 2);
		root.put(`coders/${bo.ownFileName()}`, bo.ownFileBytes());
		await driver.cycle();
		root.remove(`coders/${bo.ownFileName()}`);
		await driver.cycle();
		expect(me.query({ query: "project" }).coders).toHaveLength(2);
		await driver.cycle();
		expect(me.query({ query: "project" }).coders).toHaveLength(1);
	});

	it("saves 2 s after the last command, and at most 10 s after the first", async () => {
		const { root, me, own, driver, last } = setup();
		await driver.cycle();
		const written = () => text(root.file(`coders/${own}`)?.content ?? new Uint8Array());
		me.execute({ command: "set_name", name: "A1" }, t(), entropy(4));
		driver.commandDone();
		expect(last()?.status).toBe("unsaved");
		await vi.advanceTimersByTimeAsync(TIMING.saveDelayMs - 1);
		expect(written()).not.toContain("A1");
		await vi.advanceTimersByTimeAsync(1);
		expect(written()).toContain("A1");
		expect(last()?.status).toBe("saved");

		// Commands every second keep postponing the save, but not past 10 s.
		for (let i = 0; i < 9; i++) {
			me.execute({ command: "set_name", name: `B${i}` }, t(), entropy(5 + i));
			driver.commandDone();
			await vi.advanceTimersByTimeAsync(1_000);
		}
		expect(written()).not.toContain("B8");
		me.execute({ command: "set_name", name: "B9" }, t(), entropy(20));
		driver.commandDone();
		await vi.advanceTimersByTimeAsync(1_000);
		expect(written()).toContain("B9");
	});

	it("folds a duplicated own file into the next save, and never deletes it", async () => {
		const { root, files, me, own, driver } = setup();
		await driver.cycle();
		// The same coder on another device wrote a copy a sync client kept beside the file.
		const other = Session.open(files.project, files.units);
		other.putFile(own, root.file(`coders/${own}`)?.content ?? new Uint8Array(), t());
		other.setIdentity({ kind: "existing", coder: own.replace(/\.json$/, "") }, t(), entropy(6));
		other.execute({ command: "add_comment", unit: "r2", text: "from the laptop" }, t(), entropy(7));
		const copy = own.replace(/\.json$/, " (conflicted copy).json");
		root.put(`coders/${copy}`, other.ownFileBytes());
		await driver.cycle();
		expect(text(root.file(`coders/${own}`)?.content ?? new Uint8Array())).toContain(
			"from the laptop",
		);
		expect(root.file(`coders/${copy}`)).toBeDefined();
		const report = me.query({ query: "project" }).files.find((f) => f.name === copy);
		expect(report?.redundant).toBe(true);
	});

	it("never writes while saving is blocked, and leaves the file's bytes alone", async () => {
		const { root, me, own, driver, last } = setup();
		await driver.cycle();
		const full = root.file(`coders/${own}`)?.content ?? new Uint8Array();
		const half = full.slice(0, full.length / 2);
		root.put(`coders/${own}`, half);
		await driver.cycle();
		expect(last()?.status).toBe("blocked");
		expect(last()?.blocked).toBe("own_file_invalid");
		me.execute({ command: "set_name", name: "Changed" }, t(), entropy(8));
		driver.commandDone();
		await vi.advanceTimersByTimeAsync(TIMING.saveMaxDelayMs);
		expect(root.file(`coders/${own}`)?.content).toEqual(half);
		root.put(`coders/${own}`, full); // restored, e.g. from version history
		await driver.cycle();
		expect(text(root.file(`coders/${own}`)?.content ?? new Uint8Array())).toContain("Changed");
		expect(last()?.status).toBe("saved");
	});

	it("retries failed writes, says Not saved after 3 failures, and recovers", async () => {
		const { root, me, own, driver, last } = setup();
		await driver.cycle();
		const file = root.file(`coders/${own}`);
		if (!file) throw new Error("no own file");
		file.failWrites = new DOMException("busy", "NoModificationAllowedError");
		me.execute({ command: "set_name", name: "Later" }, t(), entropy(9));
		await driver.cycle();
		await driver.cycle();
		expect(last()?.status).toBe("unsaved");
		expect(last()?.writeError).toBe("NoModificationAllowedError");
		await driver.cycle();
		expect(last()?.status).toBe("not_saved");
		file.failWrites = null;
		await driver.cycle();
		expect(last()).toMatchObject({ status: "saved", writeError: null });
		expect(text(file.content)).toContain("Later");
	});

	it("reports a lost permission", async () => {
		const { root, me, own, driver, last } = setup();
		await driver.cycle();
		const file = root.file(`coders/${own}`);
		if (!file) throw new Error("no own file");
		file.failWrites = new DOMException("no", "NotAllowedError");
		me.execute({ command: "set_name", name: "Later" }, t(), entropy(10));
		await driver.cycle();
		expect(last()).toMatchObject({ status: "not_saved", permissionLost: true });
	});

	it("flushes at once and never runs two cycles at a time", async () => {
		const { root, me, own, driver } = setup();
		await driver.cycle();
		me.execute({ command: "set_name", name: "Now" }, t(), entropy(11));
		driver.commandDone();
		await Promise.all([driver.flush(), driver.flush(), driver.cycle()]);
		expect(text(root.file(`coders/${own}`)?.content ?? new Uint8Array())).toContain("Now");
	});

	it("stops touching the folder once the core has trapped", async () => {
		const { store } = setup();
		const fatal = new CoreFatalError("RuntimeError: unreachable");
		const dying = {
			ownFileName: () => "alex-0000.json",
			savePlan: () => {
				throw fatal;
			},
		} as unknown as Session;
		const writes = vi.spyOn(store, "writeOwn");
		const driver = new Driver(dying, store, () => {});
		await driver.cycle();
		await driver.cycle();
		expect(writes).not.toHaveBeenCalled();
	});
});
