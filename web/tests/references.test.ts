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
