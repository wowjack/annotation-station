import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { ImportJob, type ProjectFile } from "$lib/core";
import { MergeState } from "$lib/merge/state.svelte";
import { MergeStore } from "$lib/merge/stored";
import { AppSession } from "$lib/session/app-session.svelte";
import { recordDownloaded } from "$lib/session/downloads";
import { keepEarlier, listEarlier, readEarlier } from "$lib/session/earlier";
import { rememberedCopy } from "$lib/session/identity";
import {
	addProject,
	describeProject,
	type OpenedProject,
	openProject,
	ReplacedLater,
} from "$lib/session/projects";
import { listWorkingCopies } from "$lib/storage/working-copies";
import { newBrowser, newProject, show, startBrowser, T, withCoder } from "./browser";
import type { FakeDir } from "./fake-fs";
import { bytes, entropy, loadCore } from "./wasm";

let opfs: FakeDir;

beforeAll(loadCore);
beforeEach(() => {
	opfs = newBrowser();
});
afterEach(() => vi.unstubAllGlobals());

/** Made when it is first asked for, as the core has to be loaded then. */
function once<T>(make: () => T): () => T {
	let made: T | undefined;
	return () => {
		made ??= make();
		return made;
	};
}

/** Ana's project, and the same after Bo joined it. */
const alone = once(() => withCoder(newProject(), "Ana", 20));
const joined = once(() => withCoder(alone().files, "Bo", 40));
const onlyJoined = once(() => withCoder(alone().files, "Bo", 40, []));

const AS_BEFORE = "as before";
const AS_AFTER = "as after";

/** Which of the two states these files are; any other is a mistake. */
function stateOf(files: ProjectFile[]): string {
	const is = JSON.stringify(show(files));
	if (is === JSON.stringify(show(alone().files))) return AS_BEFORE;
	if (is === JSON.stringify(show(joined().files))) return AS_AFTER;
	throw new Error(`a mix: ${files.map((f) => f.path).join(", ")}`);
}

const asAna = (project: OpenedProject) =>
	AppSession.begin(project, { kind: "existing", coder: alone().id });

/** Ana's project in the browser, opened by them. */
async function anaBegins(files = alone().files): Promise<AppSession> {
	return asAna(await addProject(files));
}

const merge = (app: AppSession) => app.replace(joined().files, { what: "merge", file: "bo.zip" });

describe("replacing a project", () => {
	it("puts other files in the place of all, and keeps the state before", async () => {
		const app = await anaBegins();
		const { project, kept } = await merge(app);
		expect(stateOf(project.session.files())).toBe(AS_AFTER);
		expect(stateOf(await project.store.files())).toBe(AS_AFTER);
		const { projectId } = project;
		const followed = { what: "merge", file: "bo.zip", by: "Ana" };
		expect(await listEarlier(projectId)).toEqual([{ at: kept, followed }]);
		expect(stateOf(await readEarlier(projectId, kept))).toBe(AS_BEFORE);

		// The session that is over changes nothing any more, and does not let go of the project.
		expect(() => app.execute({ command: "set_name", name: "X" })).toThrow("being replaced");
		await app.close();
		await expect(openProject(projectId)).rejects.toThrow("another tab");

		// Going back takes away the files that were not there, and can be undone too.
		const next = await asAna(project);
		const { project: back } = await next.returnTo(kept);
		expect(stateOf(back.session.files())).toBe(AS_BEFORE);
		expect(stateOf(await back.store.files())).toBe(AS_BEFORE);
		const [last] = await listEarlier(projectId);
		expect(last?.followed).toEqual({ what: "return", to: kept, by: "Ana" });
		expect(stateOf(await readEarlier(projectId, last?.at ?? 0))).toBe(AS_AFTER);
		await back.close();
	});

	it("saves what was done last first", async () => {
		const app = await anaBegins();
		app.execute({ command: "set_name", name: "Anna" });
		const { project, kept } = await merge(app);
		const names = async (files: ProjectFile[]) =>
			files.filter((f) => new TextDecoder().decode(f.bytes).includes('"Anna"')).length;
		expect(await names(await readEarlier(project.projectId, kept))).toBe(1);
		await project.close();
	});

	it("happens completely or not at all, whenever the browser is closed", async () => {
		const seen: string[] = [];
		for (let changes = 0; ; changes++) {
			opfs = newBrowser();
			const app = await anaBegins();
			opfs.clock.endsAfter = opfs.clock.changes + changes;
			const done = await merge(app).then(
				() => true,
				() => false,
			);
			app.halt();
			startBrowser(opfs);
			// The home screen and opening the project say the same.
			const [copy] = await listWorkingCopies();
			if (copy === undefined) throw new Error("the project is gone");
			const { coders } = await describeProject(copy);
			const project = await openProject(copy.projectId);
			const state = stateOf(project.session.files());
			expect(coders.length).toBe(state === AS_AFTER ? 2 : 1);
			expect(stateOf(await project.store.files())).toBe(state);
			await project.close();
			seen.push(state);
			if (done) break;
		}
		// Up to some moment it is as before, and from then on as after.
		const first = seen.indexOf(AS_AFTER);
		expect(first).toBeGreaterThan(3);
		expect(seen.slice(first)).toEqual(seen.slice(first).map(() => AS_AFTER));
		expect(seen.length - first).toBeGreaterThan(3);
	});

	it("goes on with the work, or later, when storage is full", async () => {
		const full = new DOMException("The quota has been exceeded.", "QuotaExceededError");
		const file = Object.getPrototypeOf(opfs.put("x", ""));
		const createWritable = file.createWritable;
		const outcomes: string[] = [];
		for (let writes = 0; ; writes++) {
			opfs = newBrowser();
			const app = await anaBegins();
			const { projectId } = app.project;
			let left = writes;
			const spy = vi.spyOn(file, "createWritable").mockImplementation(function (this: unknown) {
				left -= 1;
				if (left < 0) return Promise.reject(full);
				return createWritable.call(this);
			});
			const outcome = await merge(app).then(
				() => null,
				(e: Error) => e,
			);
			spy.mockRestore();
			if (outcome === null) break;
			if (outcome instanceof ReplacedLater) {
				expect(outcome.message).toContain("(The quota has been exceeded)");
				const project = await openProject(projectId);
				expect(stateOf(project.session.files())).toBe(AS_AFTER);
				await project.close();
				outcomes.push("later");
			} else {
				expect(outcome).toBe(full);
				expect(await listEarlier(projectId)).toEqual([]);
				app.execute({ command: "set_name", name: "Anna" });
				await app.close();
				const project = await openProject(projectId);
				const { coders } = project.session.query({ query: "project" });
				expect(coders.map((c) => c.name)).toEqual(["Anna"]);
				await project.close();
				outcomes.push("not at all");
			}
		}
		expect(outcomes.slice(0, 4)).toEqual(["not at all", "not at all", "not at all", "later"]);
		expect(new Set(outcomes.slice(3))).toEqual(new Set(["later"]));
	});

	it("goes on in the same copy after a merge, and in another one after going back", async () => {
		const app = await anaBegins();
		const { projectId, session } = app.project;
		const copy = session.copyNumber();
		const { project, kept } = await merge(app);
		const next = await asAna(project);
		expect(project.session.copyNumber()).toBe(copy);
		// Others can have what this copy did after the state that it goes back to.
		const { project: back } = await next.returnTo(kept);
		expect(rememberedCopy(projectId, app.coderId)).toBeUndefined();
		await asAna(back);
		expect(back.session.copyNumber()).not.toBe(copy);
		await back.close();
	});
});

describe("adding units", () => {
	/** Ana's project with units of another file, in the place of the one that is open. */
	async function addTo(app: AppSession): Promise<AppSession> {
		const { session } = app.project;
		const job = new ImportJob();
		job.addFile("more.csv", bytes("text\nthree\n"), 1);
		const how = { update: false, repeat: false };
		const files = job.addTo(session, "long-table", {}, how, T + 9, entropy(60));
		job.free();
		const { project, kept } = await app.addUnits(files, "more.csv");
		const followed = { what: "add", file: "more.csv", by: "Ana" };
		expect(await listEarlier(project.projectId)).toEqual([{ at: kept, followed }]);
		return asAna(project);
	}

	/** Merges what Bo has, as the merge viewer does. */
	async function mergeBo(app: AppSession, bo = joined()): Promise<AppSession> {
		const merge = new MergeState(app);
		await merge.choose(bo.zip);
		const replaced = await merge.finish();
		expect(merge.error).toBeNull();
		if (replaced === null) throw new Error("not merged");
		merge.end();
		return asAna(replaced.project);
	}

	it("is work that has to be downloaded, though it is not in one's own file", async () => {
		const before = await anaBegins();
		await recordDownloaded(before.project.projectId, before.project.session.files());
		const own = show([before.project.session.ownFile()]);
		const app = await addTo(before);
		expect(show([app.project.session.ownFile()])).toEqual(own);
		expect(app.project.session.query({ query: "project" }).units).toBe(3);
		expect(app.undownloaded).toBe(true);
		// Bo has all that is in Ana's file, but not these units.
		const merged = await mergeBo(app);
		expect(merged.undownloaded).toBe(true);
		await merged.close();
	});

	it("is not what others are missing if there are no other units", async () => {
		const app = await anaBegins();
		expect(app.undownloaded).toBe(true);
		const merged = await mergeBo(app, onlyJoined());
		expect(merged.undownloaded).toBe(false);
		// Except for what Ana learned: only this browser knows since when there is Bo's code.
		const informed = await mergeBo(merged);
		expect(informed.undownloaded).toBe(true);
		await informed.close();
	});
});

describe("earlier states", () => {
	it("are the last ten, the latest first, whatever the clock says", async () => {
		const clock = vi.spyOn(Date, "now");
		const kept: number[] = [];
		for (let i = 0; i < 12; i++) {
			clock.mockReturnValue(i === 5 ? 1_000 : 2_000 + i);
			kept.push(await keepEarlier("p", alone().files, { what: "return", to: i, by: "Ana" }));
		}
		clock.mockRestore();
		expect(kept).toEqual([...kept].sort((a, b) => a - b));
		expect(new Set(kept).size).toBe(12);
		const states = await listEarlier("p");
		expect(states.map((s) => s.at)).toEqual(kept.slice(2).reverse());
		expect(states[0]?.followed).toEqual({ what: "return", to: 11, by: "Ana" });
		await expect(readEarlier("p", kept[0] ?? 0)).rejects.toThrow("no longer in this browser");
	});

	it("are there even if nothing is known about them", async () => {
		const at = await keepEarlier("p", alone().files, { what: "merge", file: "a", by: "Ana" });
		for (const note of ["{", "null", "[]", '{"what":"merge"}', '{"what":"return","by":"A"}']) {
			opfs.put(`earlier/p/${at}.json`, note);
			expect(await listEarlier("p")).toEqual([{ at, followed: null }]);
		}
		opfs.put("earlier/p/12.zip", "");
		opfs.put("earlier/p/notes.txt", "x");
		expect(await listEarlier("p")).toHaveLength(1);
		expect(stateOf(await readEarlier("p", at))).toBe(AS_BEFORE);
	});
});

describe("the file that is being merged", () => {
	const file = (name: string) => ({ name, zip: bytes(`zip of ${name}`) });
	const decided = { acts: [], notes: [{ on: { kind: "unit", unit: "r1" } as const, text: "!" }] };

	it("stays with what was decided about it, for each coder", async () => {
		const store = new MergeStore("p", "ana-0001");
		expect(await store.load()).toBeNull();
		const merge = await store.begin(file("bo.zip"));
		await store.save({ ...merge, decisions: decided });
		const again = new MergeStore("p", "ana-0001");
		expect(await again.load()).toEqual({ file: "bo.zip", decisions: decided, done: null });
		expect(await again.file()).toEqual(bytes("zip of bo.zip"));
		expect(await new MergeStore("p", "cy-0001").load()).toBeNull();
		await again.discard();
		expect(await store.load()).toBeNull();
		await expect(store.file()).rejects.toThrow("no longer in this browser");
	});

	it("is never mistaken for another one", async () => {
		for (let changes = 0; ; changes++) {
			opfs = newBrowser();
			const store = new MergeStore("p", "ana-0001");
			await store.save({ ...(await store.begin(file("bo.zip"))), decisions: decided });
			opfs.clock.endsAfter = opfs.clock.changes + changes;
			const done = await store.begin(file("cy.zip")).then(
				() => true,
				() => false,
			);
			startBrowser(opfs);
			const merge = await store.load();
			if (merge !== null) {
				expect(await store.file()).toEqual(file(merge.file).zip);
				expect(merge.decisions.notes.length).toBe(merge.file === "bo.zip" ? 1 : 0);
			}
			if (done) break;
			expect(changes).toBeLessThan(20);
		}
	});

	it("says so if it is damaged", async () => {
		const store = new MergeStore("p", "ana-0001");
		await store.begin(file("bo.zip"));
		for (const damaged of ["{", "null", "[]", '{"file":"a","decisions":{},"done":{}}']) {
			opfs.put("merges/p/ana-0001/merge.json", damaged);
			await expect(store.load()).rejects.toThrow();
		}
	});
});
