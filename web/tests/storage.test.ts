import { describe, expect, it } from "vitest";
import { coderOfPath, ProjectStore } from "$lib/storage/project-store";
import { FakeDir } from "./fake-fs";
import { bytes, text } from "./wasm";

function store(): { root: FakeDir; store: ProjectStore } {
	const root = new FakeDir();
	return { root, store: new ProjectStore(root.asHandle()) };
}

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

	it("leaves the old content when a write fails", async () => {
		const { root, store: s } = store();
		await s.write("coders/a.json", bytes("old"));
		const file = root.file("coders/a.json");
		if (!file) throw new Error("missing");
		file.failWrites = new DOMException("full", "QuotaExceededError");
		await expect(s.write("coders/a.json", bytes("new"))).rejects.toMatchObject({
			name: "QuotaExceededError",
		});
		expect(text(await s.read("coders/a.json"))).toBe("old");
	});

	it("refuses every path that is not a project file", async () => {
		const { store: s } = store();
		for (const bad of [
			"",
			"../x.json",
			"coders/../project.json",
			"a/b/c",
			"other/x.json",
			"coders/",
			"./x",
			"coders\\x.json",
		]) {
			await expect(s.write(bad, bytes("x")), bad).rejects.toThrow();
			await expect(s.read(bad), bad).rejects.toThrow();
		}
	});
});

it("knows whose file a path is", () => {
	expect(coderOfPath("coders/alex-7f3a.json")).toBe("alex-7f3a");
	for (const no of ["project.json", "data/d_0000000001.json", "coders/a/b.json", "coders/x.txt"])
		expect(coderOfPath(no), no).toBeNull();
});
