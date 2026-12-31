import { describe, expect, it } from "vitest";
import { type CodeLookup, marked, noCodes, references } from "$lib/renderers/references";

const codes: CodeLookup = {
	find: (name) =>
		({ Joy: { name: "Joy", color: "#2ec27e" }, "N/A": { name: "N/A", color: null } })[name] ?? null,
};

describe("code references", () => {
	it("takes out the codes a text names", () => {
		expect(references("I added [[Joy]] and [[N/A]].", codes)).toEqual([
			{ kind: "text", text: "I added ", match: false },
			{ kind: "code", name: "Joy", color: "#2ec27e" },
			{ kind: "text", text: " and ", match: false },
			{ kind: "code", name: "N/A", color: null },
			{ kind: "text", text: ".", match: false },
		]);
	});

	it("allows spaces inside the brackets and references side by side", () => {
		expect(references("[[ Joy ]][[Joy]]", codes).map((p) => p.kind)).toEqual(["code", "code"]);
	});

	it("leaves names that are not codes, and anything not a reference, as typed", () => {
		for (const text of ["[[Fear]]", "[Joy]", "[[Joy]", "[[]]", "[[Jo\ny]]", "[[[Joy]]]x"]) {
			const pieces = references(text, codes);
			const shown = pieces.map((p) => (p.kind === "text" ? p.text : `<${p.name}>`)).join("");
			if (text === "[[[Joy]]]x") expect(shown).toBe("[<Joy>]x");
			else expect(shown).toBe(text);
		}
		expect(references("[[Joy]]", noCodes)).toEqual([
			{ kind: "text", text: "[[Joy]]", match: false },
		]);
		expect(references("", codes)).toEqual([]);
	});

	it("reads names as long as they can be, and none that is longer", () => {
		const long = (n: number): CodeLookup => ({
			find: (name) => (name === "x".repeat(n) ? { name: "Long", color: null } : null),
		});
		// What has no other length stands for a character of its own.
		expect(references(`[[${"x".repeat(200)}]]`, long(200)).map((p) => p.kind)).toEqual(["code"]);
		expect(references(`[[${"x".repeat(201)}]]`, long(201)).map((p) => p.kind)).toEqual(["text"]);
		const wide = "😀".repeat(200);
		const found = references(`[[${wide}]]`, { find: (name) => ({ name, color: null }) });
		expect(found).toEqual([{ kind: "code", name: wide, color: null }]);
	});

	it("marks nothing if nothing is searched for", () => {
		const pieces = references("a [[Joy]]  b", codes);
		for (const search of [null, "", "   ", "\n"]) expect(marked(pieces, search)).toBe(pieces);
	});

	it.each([..."$.*+?^{}()|[]\\/-"])("looks for %s as it is typed", (typed) => {
		const text = `a${typed}b${typed}`;
		const shown = marked([{ kind: "text", text, match: false }], typed);
		const found = shown.map((p) => (p.kind === "text" ? [p.text, p.match] : []));
		expect(found).toEqual([
			["a", false],
			[typed, true],
			["b", false],
			[typed, true],
		]);
		// Nor does it mean anything together with other characters.
		expect(marked([{ kind: "text", text: "ab", match: false }], `a${typed}b`)).toEqual([
			{ kind: "text", text: "ab", match: false },
		]);
	});

	it("marks search matches in the text around them, not in the codes", () => {
		const pieces = marked(references("joy: [[Joy]] JOY", codes), "joy");
		expect(pieces).toEqual([
			{ kind: "text", text: "joy", match: true },
			{ kind: "text", text: ": ", match: false },
			{ kind: "code", name: "Joy", color: "#2ec27e" },
			{ kind: "text", text: " ", match: false },
			{ kind: "text", text: "JOY", match: true },
		]);
		expect(marked(references("a.b", codes), ".")[1]).toEqual({
			kind: "text",
			text: ".",
			match: true,
		});
	});
});
