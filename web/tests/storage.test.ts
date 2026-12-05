import { describe, expect, it } from "vitest";
import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
import { isCoderFile, narrow } from "$lib/storage/store";
import { FakeDir } from "./fake-fs";
import { bytes, text } from "./wasm";

function store(): { root: FakeDir; store: DirectoryHandleStore } {
	const root = new FakeDir();
	return { root, store: new DirectoryHandleStore(root.asHandle(), "folder") };
}

describe("DirectoryHandleStore", () => {
	it("writes, reads and lists files, creating directories as needed", async () => {
		const { store: s } = store();
		await s.write("project.json", bytes("{}"));
		await s.write("data/units.json", bytes("[1]"));
		await s.write("coders/b.json", bytes("bb"));
		await s.write("coders/a.json", bytes("a"));
		expect(text(await s.read("data/units.json"))).toBe("[1]");
		const listed = await s.list("coders");
		expect(listed.map((e) => [e.name, e.size])).toEqual([
			["a.json", 1],
			["b.json", 2],
		]);
		expect(listed[0]?.modified).toBeGreaterThan(0);
		expect((await s.list("")).map((e) => e.name)).toEqual(["project.json"]);
	});

	it("lists a missing directory as empty and fails to read a missing file", async () => {
		const { store: s } = store();
		expect(await s.list("coders")).toEqual([]);
		await expect(s.read("coders/x.json")).rejects.toMatchObject({ name: "NotFoundError" });
		await expect(s.read("project.json")).rejects.toMatchObject({ name: "NotFoundError" });
	});

	it("leaves the old content when a write fails", async () => {
		const { root, store: s } = store();
		await s.write("coders/a.json", bytes("old"));
		const file = root.file("coders/a.json");
		if (!file) throw new Error("missing");
		file.failWrites = new DOMException("locked", "NoModificationAllowedError");
		await expect(s.write("coders/a.json", bytes("new"))).rejects.toMatchObject({
			name: "NoModificationAllowedError",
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

describe("narrow", () => {
	it("writes the own file and nothing else", async () => {
		const { root, store: s } = store();
		const session = narrow(s, "alex-7f3a");
		await session.writeOwn(bytes("mine"));
		expect(text(root.file("coders/alex-7f3a.json")?.content ?? new Uint8Array())).toBe("mine");
		expect([...root.children.keys()]).toEqual(["coders"]);
	});

	it("reads and lists only coder files", async () => {
		const { root, store: s } = store();
		root.put("project.json", "{}");
		root.put("coders/bo-91be.json", "bo");
		root.put("coders/.alex.json.crswap", "swap");
		root.put("coders/~lock.json", "lock");
		root.put("coders/notes.txt", "x");
		const session = narrow(s, "alex-7f3a");
		expect((await session.listCoderFiles()).map((e) => e.name)).toEqual(["bo-91be.json"]);
		expect(text(await session.readCoderFile("bo-91be.json"))).toBe("bo");
		await expect(session.readCoderFile("../project.json")).rejects.toThrow();
		await expect(session.readCoderFile("notes.txt")).rejects.toThrow();
		expect(() => narrow(s, "../evil")).toThrow();
	});

	it("knows which files count", () => {
		expect(isCoderFile("alex-7f3a.json")).toBe(true);
		expect(isCoderFile("alex-7f3a (conflicted copy).json")).toBe(true);
		for (const no of [".x.json", "~x.json", "x.json.crswap", "desktop.ini", "a/b.json"]) {
			expect(isCoderFile(no), no).toBe(false);
		}
	});
});
