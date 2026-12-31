import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { lockProject } from "$lib/session/lock";
import { store, stored } from "$lib/storage/local";
import { newBrowser, refuseLocalStorage } from "./browser";
import { FakeDir } from "./fake-fs";
import { bytes, text } from "./wasm";

/** The stand-ins must be as strict as browsers are, or the other tests show too little. */

const contentOf = (dir: FakeDir, path: string) => text(dir.file(path)?.content ?? new Uint8Array());

describe("the fake file system", () => {
	it("refuses names that are none", async () => {
		const root = new FakeDir();
		for (const name of ["", ".", "..", "a/b", "a\\b", "../x"]) {
			await expect(root.getFileHandle(name, { create: true }), name).rejects.toThrow(TypeError);
			await expect(root.getDirectoryHandle(name, { create: true }), name).rejects.toThrow(
				TypeError,
			);
			await expect(root.removeEntry(name), name).rejects.toThrow(TypeError);
		}
		expect(root.children.size).toBe(0);
	});

	it("finds files however deep they are", () => {
		const root = new FakeDir();
		root.put("a/b/c/d.json", "deep");
		expect(contentOf(root, "a/b/c/d.json")).toBe("deep");
		for (const no of ["a", "a/b", "a/b/c/d.json/e", "a/x/c/d.json"])
			expect(root.file(no), no).toBeUndefined();
	});

	it("replaces a file only when it is closed, with all that was written", async () => {
		const root = new FakeDir();
		const file = root.put("x", "old");
		const writable = await file.createWritable();
		await writable.write(bytes("ne"));
		await writable.write(bytes("w!"));
		expect(contentOf(root, "x")).toBe("old");
		await writable.close();
		expect(contentOf(root, "x")).toBe("new!");
	});

	it("keeps what was there if asked to", async () => {
		const root = new FakeDir();
		const writable = await root.put("x", "old one").createWritable({ keepExistingData: true });
		await writable.write(bytes("new"));
		await writable.close();
		expect(contentOf(root, "x")).toBe("new one");
	});

	it("has no use for a writable that is closed or was aborted", async () => {
		const root = new FakeDir();
		const file = root.put("x", "old");
		for (const end of ["close", "abort"] as const) {
			const writable = await file.createWritable();
			await writable.write(bytes("new"));
			await writable[end]();
			await expect(writable.write(bytes("more"))).rejects.toThrow(TypeError);
			await expect(writable.close()).rejects.toThrow(TypeError);
		}
		expect(contentOf(root, "x")).toBe("new");
	});

	it("can fail at each step, and the file stays as it was", async () => {
		const root = new FakeDir();
		const file = root.put("x", "old");
		file.failWrites = new DOMException("full", "QuotaExceededError");
		for (const step of ["createWritable", "write", "close"] as const) {
			file.failsAt = step;
			const write = async () => {
				const writable = await file.createWritable();
				await writable.write(bytes("new"));
				await writable.close();
			};
			await expect(write(), step).rejects.toThrow("full");
			expect(contentOf(root, "x"), step).toBe("old");
		}
	});
});

describe("the rest of the fake browser", () => {
	beforeEach(() => void newBrowser());
	afterEach(() => vi.unstubAllGlobals());

	it("answers a request for a lock later", async () => {
		let answered = false;
		const lock = lockProject("p").then((release) => {
			answered = true;
			return release;
		});
		expect(answered).toBe(false);
		const release = await lock;
		expect(await lockProject("p")).toBeNull();
		await release?.();
		expect(await lockProject("p")).not.toBeNull();
	});

	it("stores text, and only what was stored", () => {
		expect(localStorage.getItem("toString")).toBeNull();
		localStorage.setItem("n", 1 as unknown as string);
		expect([localStorage.getItem("n"), localStorage.length, localStorage.key(0)]).toEqual([
			"1",
			1,
			"n",
		]);
		localStorage.clear();
		expect(localStorage.length).toBe(0);
	});

	it("can refuse to store anything, which the app lives with", () => {
		refuseLocalStorage();
		expect(() => localStorage.getItem("x")).toThrow("insecure");
		expect(() => Object.keys(localStorage)).toThrow("insecure");
		store("x", "1");
		expect(stored("x")).toBeNull();
	});
});
