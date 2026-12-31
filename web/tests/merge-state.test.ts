// The merge one is at (web/ARCHITECTURE.md §7.1): the file, what is decided about it, and what
// is kept of both.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { Command } from "$lib/core/types";
import { MergeState } from "$lib/merge/state.svelte";
import { AppSession } from "$lib/session/app-session.svelte";
import { addProject, openProject } from "$lib/session/projects";
import { newBrowser, newProject, withCoder } from "./browser";
import type { FakeDir } from "./fake-fs";
import { loadCore } from "./wasm";

/** What was compared, and has not been let go of yet. */
const held = vi.hoisted(() => new Set<unknown>());
vi.mock("$lib/core", async (original) => {
	const real = await original<typeof import("$lib/core")>();
	const { incoming } = real.Session.prototype;
	real.Session.prototype.incoming = function (...given) {
		const made = incoming.apply(this, given);
		held.add(made);
		const { free } = made;
		made.free = () => {
			held.delete(made);
			free();
		};
		return made;
	};
	return real;
});

let opfs: FakeDir;
beforeAll(loadCore);
beforeEach(() => {
	opfs = newBrowser();
	held.clear();
});
afterEach(() => {
	vi.useRealTimers();
	vi.restoreAllMocks();
	vi.unstubAllGlobals();
});

const create = (name: string): Command => ({ command: "create_node", kind: "code", name });
const alex = withCoderOnce();
function withCoderOnce() {
	let made: ReturnType<typeof withCoder> | null = null;
	return () => {
		made ??= withCoder(newProject(), "Alex", 20, [create("Hope")]);
		return made;
	};
}
const named = (file: File, name: string) => new File([file], name);

/** Alex at work on a project in which Bo made these codes in a copy, which is a file. */
async function begin(...codes: string[]) {
	const { files, id } = alex();
	const app = await AppSession.begin(await addProject(files), { kind: "existing", coder: id });
	const bo = withCoder(files, "Bo", 40, codes.map(create));
	const merge = new MergeState(app);
	await merge.look();
	return { app, merge, bo: named(bo.zip, "bo.zip"), bosFiles: bo.files };
}
const kept = ({ project, coderId }: AppSession) => `merges/${project.projectId}/${coderId}`;
const counts = (merge: MergeState) => {
	const { open, left_out, changes } = merge.review?.overview.all ?? {};
	return { open, left_out, changes };
};

describe("a file to merge", () => {
	it("is let go of if one leaves while it is stored", async () => {
		const { app, merge, bo } = await begin("Joy");
		const chosen = merge.choose(bo);
		await vi.waitFor(() => expect(held.size).toBe(1));
		merge.end();
		await chosen;
		expect([held.size, merge.review]).toEqual([0, null]);
		await app.close();
	});

	it("waits while another one is not finished, and then takes its place", async () => {
		const { app, merge, bo, bosFiles } = await begin("Joy");
		await merge.choose(bo);
		merge.review?.decideAll("leave");
		const cleo = withCoder(bosFiles, "Cleo", 60, [create("Grief")]).zip;
		await merge.choose(named(cleo, "cleo.zip"));
		expect([merge.waiting?.name, merge.stored?.file]).toEqual(["cleo.zip", "bo.zip"]);
		expect(held.size).toBe(1);
		await merge.chooseWaiting();
		expect([merge.waiting, merge.stored?.file, held.size]).toEqual([null, "cleo.zip", 1]);
		merge.end();
		expect(held.size).toBe(0);
		await app.close();
	});

	it("is not begun if there came to be nothing new in it while it waited", async () => {
		const { app, merge, bo } = await begin("Joy");
		await merge.choose(bo);
		// It has only what is here already.
		const same = new Uint8Array(await alex().zip.arrayBuffer());
		merge.waiting = { name: "cleo.zip", zip: same };
		const before = merge.review;
		await merge.chooseWaiting();
		expect(merge.nothingNew?.file).toBe("cleo.zip");
		expect([merge.stored?.file, merge.review === before, held.size]).toEqual(["bo.zip", true, 1]);
		merge.end();
		await app.close();
	});

	it("is not taken up twice at once", async () => {
		const { app, merge } = await begin("Joy");
		const work = vi.fn(() => Promise.reject(new Error("no space")));
		const both = [merge.replace("One…", work), merge.replace("Two…", work)];
		expect(await Promise.all(both)).toEqual([null, null]);
		expect(work).toHaveBeenCalledOnce();
		merge.end();
		await app.close();
	});
});

describe("what is kept of a merge", () => {
	it.each([
		["not JSON", "{"],
		["of another kind", '{"file":7}'],
	])("can be discarded if it is damaged: %s", async (_, damaged) => {
		const { app, merge, bo } = await begin("Joy");
		await merge.choose(bo);
		merge.end();
		opfs.put(`${kept(app)}/merge.json`, damaged);
		const again = new MergeState(app);
		await again.look();
		expect([again.unreadable, again.unfinished]).toEqual([true, false]);
		expect(again.error).not.toBeNull();
		// It is said each time somebody looks, not only the first time.
		again.leave();
		await again.look();
		expect(again.error).not.toBeNull();
		await again.discard();
		expect([again.unreadable, again.error]).toEqual([false, null]);
		expect(opfs.file(`${kept(app)}/merge.json`)).toBeUndefined();
		expect(opfs.file(`${kept(app)}/theirs.zip`)).toBeUndefined();
		await again.look();
		expect(again.error).toBeNull();
		await app.close();
	});

	it("does not keep one from merging another file if it is damaged", async () => {
		const { app, merge, bo } = await begin("Joy");
		merge.end();
		opfs.put(`${kept(app)}/merge.json`, "{");
		const again = new MergeState(app);
		await again.look();
		await again.choose(bo);
		expect([again.unreadable, again.error, again.stored?.file]).toEqual([false, null, "bo.zip"]);
		// That Bo joined, and the code.
		expect(counts(again)).toEqual({ open: 0, left_out: 0, changes: 2 });
		again.end();
		await app.close();
	});

	it("is there again after the project was closed", async () => {
		const { app, merge, bo } = await begin("Joy", "Grief");
		await merge.choose(bo);
		merge.review?.decideAll("leave");
		await app.close();
		const project = await openProject(app.project.projectId);
		const next = await AppSession.begin(project, { kind: "existing", coder: app.coderId });
		const again = new MergeState(next);
		await again.look();
		expect(counts(again)).toEqual({ open: 0, left_out: 2, changes: 3 });
		again.end();
		await next.close();
	});
});

describe("what is decided", () => {
	it("can be a note, and says why if it cannot", async () => {
		const { app, merge, bo } = await begin("Joy");
		await merge.choose(bo);
		const { review } = merge;
		review?.move(1);
		const on = review?.detail?.on;
		if (!review || !on) throw new Error("nothing to comment on");
		const decided = review.decided;
		expect(review.note(on, "Why?")).toBeNull();
		expect(review.detail?.note).toBe("Why?");
		for (const refused of ["bell \u0007", "x".repeat(10_001)]) {
			expect(review.note(on, refused)).toMatch(/A note must/);
			expect(review.detail?.note).toBe("Why?");
		}
		expect(review.note(on, "")).toBeNull();
		expect(review.detail?.note).toBe("");
		// That is no decision about the change.
		expect(review.decided).toBe(decided);
		merge.end();
		expect(review.note(on, "too late")).toBeNull();
		await app.close();
	});

	it("is not an earlier text while a name that is written anew is empty", async () => {
		const { app, merge, bosFiles } = await begin();
		const [hope] = app.query({ query: "codebook" }).tree;
		if (!hope) throw new Error("no code");
		const rename = (name: string): Command => ({ command: "edit_node", id: hope.id, name });
		app.execute(rename("Trust"));
		const bo = withCoder(bosFiles, "Bo", 60, [rename("Faith")]).zip;
		await merge.choose(named(bo, "bo.zip"));
		const { review } = merge;
		const change = review?.item?.changes[0]?.change;
		if (!review || !change) throw new Error("nothing to decide");
		const fate = () => review.item?.changes[0]?.fate;
		review.write(change, "T");
		expect(fate()).toEqual({ fate: "write", text: "T" });
		for (const refused of ["", "  ", "bell \u0007"]) {
			review.write(change, refused);
			expect([refused, fate(), counts(merge).open]).toEqual([refused, { fate: "open" }, 1]);
			review.write(change, "Love");
			expect(counts(merge).open).toBe(0);
		}
		merge.end();
		review.write(change, "too late");
		await app.close();
	});

	it("can be made for one, for the list and by going through what is open", async () => {
		const { app, merge, bo } = await begin("Joy", "Relief", "Grief");
		// Both made a code with this name, in different places: they can be the same.
		const group = app.execute({ command: "create_node", kind: "group", name: "Feelings" });
		app.execute({ ...create("Relief"), parent: group.created[0] } as Command);
		await merge.choose(bo);
		const { review } = merge;
		if (!review) throw new Error("nothing new");
		expect(counts(merge)).toEqual({ open: 1, left_out: 0, changes: 4 });
		expect(review.filter.show).toBe("to_decide");
		review.nextOpen();
		expect(review.item?.node?.name).toBe("Relief");
		if (review.item) review.decideItem(review.item, "leave");
		expect(counts(merge)).toEqual({ open: 0, left_out: 1, changes: 4 });
		review.nextOpen();
		review.show({ show: "everything", section: null, by: null });
		review.decideAll("leave");
		expect([counts(merge).left_out, review.decided]).toEqual([3, 2]);
		for (let i = 0; i < 5; i++) review.move(1);
		expect(review.index).toBe(review.list.items.length - 1);
		merge.end();
		await app.close();
	});
});
