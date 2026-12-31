// The file that units are made from: which one counts, and that the core lets go of the others.
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { Source } from "$lib/import/source.svelte";
import { loadCore } from "./wasm";

/** The files that the core was given, and has not let go of yet. */
const held = vi.hoisted(() => new Set<unknown>());
vi.mock("$lib/core", async (original) => {
	const real = await original<typeof import("$lib/core")>();
	class ImportJob extends real.ImportJob {
		constructor(...file: ConstructorParameters<typeof real.ImportJob>) {
			super(...file);
			held.add(this);
			const { free } = this;
			this.free = () => {
				held.delete(this);
				free();
			};
		}
	}
	return { ...real, ImportJob };
});

beforeAll(loadCore);
afterEach(() => {
	vi.restoreAllMocks();
	held.clear();
});

const source = () => new Source((job, importer, options) => job.preview(importer, options));

/** A file that is read once `read` is called. */
function slow(name: string, content: string) {
	const file = new File([content], name);
	const all = file.arrayBuffer();
	let read = () => {};
	const wait = new Promise<void>((resolve) => {
		read = resolve;
	});
	vi.spyOn(file, "arrayBuffer").mockImplementation(() => wait.then(() => all));
	return { file, read };
}

describe("choosing a file", () => {
	it("reads it with the importer that is for it", async () => {
		const s = source();
		await s.chooseFile(new File(["text\none\n"], "a.csv"));
		expect([s.fileName, s.importer, s.error]).toEqual(["a.csv", "long-table", null]);
		expect(s.preview.result?.total).toBe(1);
	});

	it.each([
		["the one before is read last", ["b", "a"]],
		["it is read last", ["a", "b"]],
	])("counts the last one if %s", async (_, order) => {
		const s = source();
		const files = { a: slow("a.csv", "text\none\n"), b: slow("b.csv", "text\none\ntwo\n") };
		const chosen = [s.chooseFile(files.a.file), s.chooseFile(files.b.file)];
		for (const name of order) {
			files[name as "a" | "b"].read();
			await new Promise((resolve) => setTimeout(resolve));
		}
		await Promise.all(chosen);
		expect([s.fileName, s.preview.result?.total]).toEqual(["b.csv", 2]);
		expect(held.size).toBe(1);
		s.free();
		expect(held.size).toBe(0);
	});

	it("comes to nothing if one leaves meanwhile", async () => {
		const s = source();
		const { file, read } = slow("a.csv", "text\none\n");
		const chosen = s.chooseFile(file);
		s.free();
		read();
		await chosen;
		expect([s.job, s.fileName, s.error, held.size]).toEqual([null, "", null, 0]);
	});

	it("shows nothing of the one before if there is none, or it is refused", async () => {
		const s = source();
		const good = new File(["text\none\n"], "a.csv");
		const large = new File([], "large.csv");
		Object.defineProperty(large, "size", { value: 50 * 1024 * 1024 + 1 });
		const read = vi.spyOn(large, "arrayBuffer");
		for (const [next, error] of [
			[undefined, null],
			[large, "large.csv is 50.0 MB; source files can be at most 50 MB"],
			[new File(["text\none\n"], ""), expect.stringContaining("needs a name")],
		] as const) {
			await s.chooseFile(good);
			expect(s.job).not.toBeNull();
			await s.chooseFile(next);
			expect([s.job, s.fileName, s.importer, s.error]).toEqual([null, "", "", error]);
			expect(held.size).toBe(0);
		}
		expect(read).not.toHaveBeenCalled();
	});
});
