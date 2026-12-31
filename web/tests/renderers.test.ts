import { describe, expect, it } from "vitest";
import { LANGUAGES } from "$lib/renderers/languages";
import { rendererFor, renderers, resolveOptions } from "$lib/renderers/registry";

describe("the renderer registry", () => {
	it("has unique ids and valid option specs", () => {
		const ids = renderers.map((r) => r.id);
		expect(new Set(ids).size).toBe(ids.length);
		expect(ids).toEqual(["text", "featured", "code", "diff-prev"]);
		for (const r of renderers) {
			const keys = r.options.map((o) => o.key);
			expect(new Set(keys).size).toBe(keys.length);
			for (const spec of r.options) {
				if (spec.kind === "choice") {
					const values = spec.choices.map((c) => c.value);
					expect(new Set(values).size).toBe(values.length);
					expect(spec.default === null || values.includes(spec.default)).toBe(true);
				}
			}
		}
	});

	it("draws an unknown renderer as text and says so", () => {
		expect(rendererFor("sparkle")).toMatchObject({ known: false, def: { id: "text" } });
		expect(rendererFor("code")).toMatchObject({ known: true, def: { id: "code" } });
	});

	it("offers every language, plain first", () => {
		const code = rendererFor("code").def.options[0];
		expect(code?.kind === "choice" && code.choices.map((c) => c.value)).toEqual(
			LANGUAGES.map((l) => l.id),
		);
		expect(code?.kind === "choice" && code.default).toBe("plain");
	});
});

describe("resolveOptions", () => {
	const specs = rendererFor("code").def.options;

	it("keeps valid values and drops keys the renderer does not know", () => {
		expect(resolveOptions(specs, { language: "rust", extra: 3 })).toEqual({ language: "rust" });
	});

	it("replaces missing, mistyped or unknown values by the default", () => {
		for (const language of [undefined, 7, ["python"], "klingon"]) {
			const options = language === undefined ? {} : { language };
			expect(resolveOptions(specs, options as never)).toEqual({ language: "plain" });
		}
	});

	it("does not take what every object has for an answer", () => {
		const named = (key: string) =>
			[{ key, label: "", help: "", required: false, kind: "text", default: "d" }] as const;
		for (const key of ["constructor", "toString", "__proto__", "valueOf"]) {
			const inherited = Object.create({ [key]: "inherited" });
			const resolved = resolveOptions([...named(key)], inherited);
			expect(Object.values(resolved).concat(key === "__proto__" ? "d" : [])).toEqual(["d"]);
		}
		expect(resolveOptions([...named("constructor")], { constructor: "x" } as never)).toEqual({
			constructor: "x",
		});
	});

	it("checks every kind of spec", () => {
		const all = [
			{
				key: "m",
				label: "",
				help: "",
				required: false,
				kind: "multi_choice" as const,
				choices: [{ value: "a", label: "" }],
				default: [],
			},
			{ key: "t", label: "", help: "", required: false, kind: "text" as const, default: "d" },
			{
				key: "i",
				label: "",
				help: "",
				required: false,
				kind: "integer" as const,
				min: 1,
				max: 5,
				default: null,
			},
			{ key: "f", label: "", help: "", required: false, kind: "flag" as const, default: false },
		];
		expect(resolveOptions(all, { m: ["a"], t: "x", i: 5, f: true })).toEqual({
			m: ["a"],
			t: "x",
			i: 5,
			f: true,
		});
		for (const i of [Number.NaN, Number.POSITIVE_INFINITY, 2.5, 0, -1, "3", null, 2 ** 53])
			expect(resolveOptions(all, { i } as never), String(i)).not.toHaveProperty("i");
		// Out of range with no default: left out, as a form leaves it unanswered.
		expect(resolveOptions(all, { m: ["b"], t: 1, i: 6, f: "yes" })).toEqual({
			m: [],
			t: "d",
			f: false,
		});
	});
});
