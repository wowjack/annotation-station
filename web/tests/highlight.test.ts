import { afterEach, describe, expect, it, vi } from "vitest";
import { splitLines } from "$lib/renderers/highlight.svelte";

const core = vi.hoisted(() => ({ create: vi.fn(), load: vi.fn() }));

// The real highlighter, but told how often it is made and what it loads.
vi.mock("shiki/core", async (original) => {
	const real = await original<typeof import("shiki/core")>();
	return {
		...real,
		createHighlighterCore: async (options: Parameters<typeof real.createHighlighterCore>[0]) => {
			await core.create();
			const made = await real.createHighlighterCore(options);
			return {
				...made,
				loadLanguage: async (...languages: Parameters<typeof made.loadLanguage>) => {
					await core.load();
					return made.loadLanguage(...languages);
				},
			};
		},
	};
});

afterEach(() => {
	core.create.mockReset();
	core.load.mockReset();
	vi.resetModules();
});

describe("splitLines", () => {
	it.each([
		["", []],
		["a", ["a"]],
		["a\n", ["a"]],
		["a\nb", ["a", "b"]],
		["a\r\nb\r\n", ["a", "b"]],
		["a\n\n", ["a", ""]],
		["\n", [""]],
		// On its own it ends no line, as in the core's diff.
		["a\rb", ["a\rb"]],
		["a\r", ["a\r"]],
		["a\r\r\nb", ["a\r", "b"]],
	])("splits %j as the core does", (value, lines) => expect(splitLines(value)).toEqual(lines));
});

describe("the highlighter", () => {
	const fresh = () => import("$lib/renderers/shiki");

	it("is made once, and loads each language once, however many ask at a time", async () => {
		const { tokenize } = await fresh();
		const all = await Promise.all([
			tokenize("let a = 1;", "rust"),
			tokenize("let b = 2;\nb", "rust"),
			tokenize("a = 1", "python"),
		]);
		expect(all.map((lines) => lines.length)).toEqual([1, 2, 1]);
		await tokenize("fn main() {}", "rust");
		expect(core.create).toHaveBeenCalledTimes(1);
		expect(core.load).toHaveBeenCalledTimes(2);
		const [line = []] = all[0] ?? [];
		expect(line.map((token) => token.content).join("")).toBe("let a = 1;");
		for (const { light, dark } of line) expect([light, dark]).not.toContain(undefined);
	});

	it("is made again if that failed, as when the network is gone for a moment", async () => {
		const { tokenize } = await fresh();
		core.create.mockRejectedValueOnce(new Error("no network"));
		const first = await Promise.allSettled([tokenize("a", "rust"), tokenize("a", "python")]);
		expect(first.map((r) => r.status)).toEqual(["rejected", "rejected"]);
		await expect(tokenize("a", "rust")).resolves.toHaveLength(1);
		expect(core.create).toHaveBeenCalledTimes(2);
	});

	it("loads a language again if that failed", async () => {
		const { tokenize } = await fresh();
		core.load.mockRejectedValueOnce(new Error("no network"));
		await expect(tokenize("a", "rust")).rejects.toThrow("no network");
		await expect(tokenize("a", "rust")).resolves.toHaveLength(1);
		expect(core.create).toHaveBeenCalledTimes(1);
	});
});
