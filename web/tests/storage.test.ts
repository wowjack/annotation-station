import { afterEach, describe, expect, it, vi } from "vitest";
import { forgetAll, store as remember, stored } from "$lib/storage/local";
import { coderOfPath, ProjectStore } from "$lib/storage/project-store";
import { Shelf } from "$lib/storage/shelf";
import { deleteWorkingCopy } from "$lib/storage/working-copies";
import { newBrowser, refuseLocalStorage } from "./browser";
import { FakeDir, type FakeFile } from "./fake-fs";
import { bytes, text } from "./wasm";

function store(): { root: FakeDir; store: ProjectStore } {
	const root = new FakeDir();
	return { root, store: new ProjectStore(root.asHandle()) };
}

function fileAt(root: FakeDir, path: string): FakeFile {
	const file = root.file(path);
	if (!file) throw new Error(`${path} is missing`);
	return file;
}

afterEach(() => vi.unstubAllGlobals());

describe("ProjectStore", () => {
	it("writes, reads and lists files, creating directories as needed", async () => {
		const { store: s } = store();
		expect(await s.files()).toEqual([]);
		await s.write("data/d_0000000001.json", bytes("[1]"));
		await s.write("coders/b.json", bytes("bb"));
		await s.write("coders/a.json", bytes("a"));
		// Without `project.json` it is not a project.
		expect(await s.files()).toEqual([]);
		await s.write("project.json", bytes("{}"));
		expect(text(await s.read("data/d_0000000001.json"))).toBe("[1]");
		expect((await s.files()).map((f) => [f.path, text(f.bytes)])).toEqual([
			["project.json", "{}"],
			["data/d_0000000001.json", "[1]"],
			["coders/a.json", "a"],
			["coders/b.json", "bb"],
		]);
	});

	it("leaves out what is not a project's file", async () => {
		const { root, store: s } = store();
		root.put("project.json", "{}");
		root.put("notes.json", "{}");
		root.put("coders/a.json", "a");
		root.put("coders/a.json.crswap", "half written");
		root.put("coders/old/a.json", "x");
		expect((await s.files()).map((f) => f.path)).toEqual(["project.json", "coders/a.json"]);
	});

	it("knows when a coder's file was last written", async () => {
		const { root, store: s } = store();
		expect(await s.lastSaved()).toBeNull();
		await s.write("coders/a.json", bytes("a"));
		await s.write("coders/b.json", bytes("b"));
		expect(await s.lastSaved()).toBe(root.file("coders/b.json")?.lastModified);
	});

	it("fails to read a missing file", async () => {
		const { store: s } = store();
		for (const path of ["project.json", "coders/x.json"])
			await expect(s.read(path)).rejects.toMatchObject({ name: "NotFoundError" });
	});

	it.each([
		"createWritable",
		"write",
		"close",
	] as const)("leaves the old content when %s fails", async (step) => {
		const { root, store: s } = store();
		await s.write("coders/a.json", bytes("old"));
		const file = fileAt(root, "coders/a.json");
		const abort = vi.fn();
		const createWritable = file.createWritable.bind(file);
		vi.spyOn(file, "createWritable").mockImplementation(async (options) => {
			const writable = await createWritable(options);
			return { ...writable, abort: async () => abort(await writable.abort()) };
		});
		file.failWrites = new DOMException("full", "QuotaExceededError");
		file.failsAt = step;
		await expect(s.write("coders/a.json", bytes("new"))).rejects.toBe(file.failWrites);
		// What was begun is given up, or the browser would keep its copy of the file.
		expect(abort).toHaveBeenCalledTimes(step === "createWritable" ? 0 : 1);
		expect(text(await s.read("coders/a.json"))).toBe("old");
		file.failWrites = null;
		await s.write("coders/a.json", bytes("new"));
		expect(text(await s.read("coders/a.json"))).toBe("new");
	});

	it("takes a file that was never finished for one that is not there", async () => {
		const { root, store: s } = store();
		// Browsers make a file, empty, before its first content is written.
		root.put("project.json", "");
		root.put("coders/a.json", "a");
		root.put("coders/b.json", "");
		await expect(s.read("project.json")).rejects.toMatchObject({ name: "NotFoundError" });
		expect(await s.files()).toEqual([]);
		root.put("project.json", "{}");
		expect((await s.files()).map((f) => f.path)).toEqual(["project.json", "coders/a.json"]);
		expect(await s.lastSaved()).toBe(root.file("coders/a.json")?.lastModified);
	});

	it.each([
		"",
		"../x.json",
		"coders/../project.json",
		"a/b/c",
		"other/x.json",
		"coders/",
		"./x",
		"coders\\x.json",
		"evil.txt",
		"notes.json",
		"data",
		"coders",
		"coders/foo.txt",
		"coders/.json",
		"coders/..json",
		"coders/x.json/",
		"coders/a b.json",
		"data/a.json.crswap",
		"data/a\\b.json",
		"/project.json",
		"project.json\n",
	])("refuses %j, which is not a project file", async (bad) => {
		const { root, store: s } = store();
		await expect(s.write(bad, bytes("x"))).rejects.toThrow("not a project file");
		await expect(s.read(bad)).rejects.toThrow("not a project file");
		expect(root.children.size).toBe(0);
	});
});

it("knows whose file a path is", () => {
	expect(coderOfPath("coders/alex-7f3a.json")).toBe("alex-7f3a");
	for (const no of [
		"project.json",
		"data/d_0000000001.json",
		"coders/a/b.json",
		"coders/x.txt",
		"coders/..json",
		"coders/a\\b.json",
		"coders/alex-7f3a.json\n",
	])
		expect(coderOfPath(no), no).toBeNull();
});

describe("what is kept beside a project", () => {
	it("is looked for and deleted without making anything", async () => {
		const opfs = newBrowser();
		const shelf = new Shelf("merges", ["p", "ana"]);
		expect(await shelf.read("theirs.zip")).toBeNull();
		expect(await shelf.names()).toEqual([]);
		await shelf.remove("theirs.zip");
		// Whoever deletes a project may do so because nothing fits in any more.
		await deleteWorkingCopy("p");
		expect(opfs.clock.changes).toBe(0);
		expect(opfs.children.size).toBe(0);
		await shelf.write("theirs.zip", bytes("x"));
		expect(await shelf.names()).toEqual(["theirs.zip"]);
		await deleteWorkingCopy("p");
		expect(await shelf.names()).toEqual([]);
	});
});

describe("localStorage", () => {
	it("forgets the entries asked for, and no others", () => {
		newBrowser();
		for (const key of ["a/1", "a/2", "b/1"]) remember(key, "x");
		forgetAll((key) => key.startsWith("a/"));
		expect(Object.keys(localStorage)).toEqual(["b/1"]);
		remember("b/1", null);
		expect(stored("b/1")).toBeNull();
	});

	it("is as if it were empty where the browser refuses it", () => {
		refuseLocalStorage();
		remember("a", "x");
		remember("a", null);
		forgetAll(() => true);
		expect(stored("a")).toBeNull();
	});
});
