import { describe, expect, it } from "vitest";
import {
	contrast,
	DIFFERS,
	type FourColors,
	luminance,
	mix,
	textOn,
	tokens,
} from "../src/lib/palette";
import { ACCENTS, fourColors, parseColors, THEMES } from "../src/lib/theme";
import { PALE } from "../src/lib/workspace/colors";

/** The colors codes get by themselves (crates/core/src/model.rs). */
const CODES = [
	"#1c71d8",
	"#2ec27e",
	"#e5a50a",
	"#c64600",
	"#c01c28",
	"#813d9c",
	"#865e3c",
	"#0e7c86",
	"#d6336c",
	"#5e5c64",
	"#3a944a",
	"#9a6d00",
];

/** Everything that has to be readable and is not, with these colors. */
function unreadable(theme: FourColors, accent: string, dark: boolean): string[] {
	const t = tokens({ theme, accent }, dark) as Record<string, string>;
	const of = (name: string) => t[name] as string;
	const out: string[] = [];
	const check = (text: string, behind: string, ratio: number, what: string) => {
		const found = contrast(text, behind);
		if (found < ratio) out.push(`${what}: ${found.toFixed(2)} (${text} on ${behind})`);
	};
	for (const page of ["background", "card", "popover", "secondary", "muted", "accent", "code"])
		for (const text of ["foreground", "muted-foreground"])
			check(of(text), of(page), 4.5, `${text} on ${page}`);
	for (const page of ["background", "card", "secondary", "accent"])
		for (const text of ["destructive", "warning"])
			check(of(text), of(page), 4.5, `${text} on ${page}`);
	const differing = mix(of("background"), of("attention"), DIFFERS);
	for (const text of ["foreground", "muted-foreground", "destructive", "warning"])
		check(of(text), differing, 4.5, `${text} on a row that differs`);
	for (const page of ["background", "card", "secondary"])
		check(of("attention"), of(page), 3, `attention on ${page}`);
	for (const page of ["background", "card"])
		check(of("destructive"), mix(of(page), of("destructive"), 0.2), 4.5, "destructive button");
	for (const button of ["primary", "primary-hover"])
		check(of("primary-foreground"), of(button), 4.5, button);
	// Focus rings and the borders of pressed buttons are also on what is pointed at or chosen.
	for (const page of ["background", "card", "popover", "secondary", "muted", "accent"])
		for (const control of ["primary", "ring"])
			check(of(control), of(page), 3, `${control} on ${page}`);
	return out;
}

describe("tokens", () => {
	it("uses the theme's colors as they are: dark to light, or light to dark", () => {
		const theme: FourColors = ["#222831", "#393e46", "#948979", "#dfd0b8"];
		const dark = tokens({ theme, accent: "#00adb5" }, true);
		expect(dark).toMatchObject({
			background: "#222831",
			secondary: "#393e46",
			foreground: "#dfd0b8",
			primary: "#00adb5",
		});
		const light = tokens({ theme, accent: "#00adb5" }, false);
		expect(light).toMatchObject({ background: "#dfd0b8", foreground: "#222831" });
		// Darker than the one chosen, only as far as it has to be.
		expect(contrast(light.primary as string, light.secondary as string)).toBeCloseTo(3, 0);
		const turned = [...theme].reverse() as FourColors;
		expect(tokens({ theme: turned, accent: "#00adb5" }, true)).toEqual(dark);
	});

	it("keeps everything readable in every theme with every accent", () => {
		for (const { name, colors } of THEMES)
			for (const accent of ACCENTS)
				for (const dark of [true, false])
					expect(unreadable(colors, accent.color, dark), `${name} ${accent.name} ${dark}`).toEqual(
						[],
					);
	});

	it("has white text on buttons in the light, whatever the accent", () => {
		for (const { name, colors } of THEMES)
			for (const { name: accent, color } of ACCENTS) {
				const { "primary-foreground": text } = tokens({ theme: colors, accent: color }, false);
				expect(text, `${name} ${accent}`).toBe("#ffffff");
			}
	});

	it("sets what is chosen apart from the page and from what is only pointed at", () => {
		for (const { name, colors } of THEMES)
			for (const { name: accent, color } of ACCENTS)
				for (const dark of [true, false]) {
					const t = tokens({ theme: colors, accent: color }, dark) as Record<string, string>;
					const what = `${name} ${accent} ${dark}`;
					expect(t.accent, what).not.toBe(t.muted);
					expect(contrast(t.accent as string, t.background as string), what).toBeGreaterThan(1.1);
				}
	});

	it("keeps everything readable with any colors", () => {
		let seed = 1;
		const color = () => {
			seed = (seed * 48271) % 2147483647;
			return `#${(seed % 0x1000000).toString(16).padStart(6, "0")}`;
		};
		const some: FourColors[] = [
			["#000000", "#000000", "#000000", "#000000"],
			["#ffffff", "#ffffff", "#ffffff", "#ffffff"],
			["#777777", "#777777", "#777777", "#777777"],
			["#ffd1dc", "#fffacd", "#d5f5e3", "#e8daef"],
		];
		for (let i = 0; i < 3000; i++) some.push([color(), color(), color(), color()]);
		for (const theme of some)
			for (const dark of [true, false]) {
				const accent = color();
				expect(unreadable(theme, accent, dark), `${theme} ${accent} ${dark}`).toEqual([]);
			}
	});

	it("keeps names readable on rows that others coded", () => {
		const found: string[] = [];
		for (const { name, colors } of THEMES)
			for (const dark of [true, false]) {
				const t = tokens({ theme: colors, accent: "#00adb5" }, dark) as Record<string, string>;
				for (const code of CODES) {
					const row = mix(t.background as string, code, PALE);
					const ratio = contrast(t.foreground as string, row);
					if (ratio < 4.5) found.push(`${name} ${dark ? "dark" : "light"} ${code} ${ratio}`);
				}
			}
		expect(found).toEqual([]);
	});
});

describe("colors", () => {
	it("measures contrast as WCAG does", () => {
		expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
		expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
		expect(luminance("#ffffff")).toBeCloseTo(1);
		expect(mix("#000000", "#ffffff", 0.5)).toBe("#808080");
		expect([textOn("#e5a50a"), textOn("#813d9c")]).toEqual(["#000000", "#ffffff"]);
	});

	it("does not calculate with what is no color", () => {
		expect(luminance("#FFFFFF")).toBeCloseTo(1);
		for (const no of ["", "red", "#fff", "#ggg000", "#1234567", " #123456", "123456", "#12 456"])
			for (const use of [luminance, textOn, (c: string) => mix(c, "#000000", 0)])
				expect(() => use(no), no).toThrow("not a color");
	});

	it("reads four colors however they are written, and nothing else", () => {
		const four = ["#222831", "#393e46", "#948979", "#dfd0b8"];
		for (const text of ["#222831, #393E46, #948979, #DFD0B8", "222831 393e46\n948979;dfd0b8 "])
			expect(fourColors(text)).toEqual(four);
		for (const text of ["", "#222831", "#222831 #393e46 #948979", "#222831 #393e46 #948979 red"])
			expect(fourColors(text)).toBeNull();
		expect(fourColors(`${four.join(" ")} #ffffff`)).toBeNull();
	});

	it("does not trust what is stored", () => {
		const usual = parseColors(null);
		for (const bad of ["{", "null", "[]", '{"theme":["red","x","y","z"],"accent":"url(x)"}'])
			expect(parseColors(bad)).toEqual(usual);
		const good = { theme: ["#000000", "#111111", "#222222", "#333333"], accent: "#ff00ab" };
		expect(parseColors(JSON.stringify(good))).toEqual(good);
		expect(
			parseColors(
				JSON.stringify(good)
					.toUpperCase()
					.replace(/THEME|ACCENT/g, (key) => key.toLowerCase()),
			),
		).toEqual(good);
		// Each may change what they get.
		parseColors(null).theme[0] = "#ffffff";
		parseColors("{").accent = "#ffffff";
		expect(parseColors(null)).toEqual(usual);
		expect(parseColors("{")).toEqual(usual);
	});
});
