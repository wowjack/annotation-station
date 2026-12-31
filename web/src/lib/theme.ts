/**
 * How the app looks in this browser (web/ARCHITECTURE.md §11): light or dark, the system's
 * setting unless the user chose one, and the colors. The `dark` class on the root element and the
 * color tokens on it are what the styles look at.
 */
import { type Colors, type FourColors, tokens } from "./palette";
import { store, stored } from "./storage/local";

export type Appearance = "system" | "light" | "dark";

export const THEMES: { name: string; colors: FourColors }[] = [
	{ name: "Slate and paper", colors: ["#1f2630", "#333c49", "#a3917a", "#f4ede1"] },
	{ name: "Slate and sand", colors: ["#222831", "#393e46", "#948979", "#dfd0b8"] },
	{ name: "Neutral", colors: ["#0a0a0a", "#262626", "#a1a1a1", "#ffffff"] },
	{ name: "Forest", colors: ["#1a3636", "#40534c", "#677d6a", "#e8dfca"] },
	{ name: "Ocean", colors: ["#1b262c", "#0f4c75", "#3282b8", "#bbe1fa"] },
	{ name: "Plum", colors: ["#352f44", "#5c5470", "#b9b4c7", "#faf0e6"] },
];

export const ACCENTS: { name: string; color: string }[] = [
	{ name: "Teal", color: "#00adb5" },
	{ name: "Blue", color: "#3b82f6" },
	{ name: "Purple", color: "#8b5cf6" },
	{ name: "Pink", color: "#ec4899" },
	{ name: "Red", color: "#ef4444" },
	{ name: "Orange", color: "#f97316" },
	{ name: "Green", color: "#22a55e" },
];

/** Made anew each time, so that nobody changes them for the others. */
const usual = (): Colors => ({
	theme: ["#1f2630", "#333c49", "#a3917a", "#f4ede1"],
	accent: "#00adb5",
});

const APPEARANCE_KEY = "annotation-station/theme";
const COLORS_KEY = "annotation-station/colors";
const system = () => window.matchMedia("(prefers-color-scheme: dark)");

const isColor = (v: unknown): v is string => typeof v === "string" && /^#[0-9a-f]{6}$/.test(v);

/** The four colors in a text such as "#222831, #393E46, #948979, #DFD0B8", if it has four. */
export function fourColors(text: string): FourColors | null {
	const found = text.match(/[0-9a-z]+/gi) ?? [];
	const colors = found.map((c) => `#${c.toLowerCase()}`);
	return colors.length === 4 && colors.every(isColor) ? (colors as FourColors) : null;
}

/** Checks what was stored or chosen: it ends up in the page's styles. */
export function parseColors(stored: string | null): Colors {
	try {
		const { theme, accent } = JSON.parse((stored ?? "{}").toLowerCase());
		return {
			theme:
				Array.isArray(theme) && theme.length === 4 && theme.every(isColor)
					? (theme as FourColors)
					: usual().theme,
			accent: isColor(accent) ? accent : usual().accent,
		};
	} catch {
		return usual();
	}
}

function chosenAppearance(): Appearance {
	const value = stored(APPEARANCE_KEY);
	return value === "light" || value === "dark" ? value : "system";
}

let appearance: Appearance = "system";
let colors: Colors = usual();

export const currentAppearance = (): Appearance => appearance;
export const currentColors = (): Colors => colors;

function apply(): void {
	const root = document.documentElement;
	const dark = appearance === "dark" || (appearance === "system" && system().matches);
	root.classList.toggle("dark", dark);
	for (const [name, value] of Object.entries(tokens(colors, dark)))
		root.style.setProperty(`--${name}`, value);
}

export function chooseAppearance(chosen: Appearance): void {
	appearance = chosen;
	store(APPEARANCE_KEY, chosen === "system" ? null : chosen);
	apply();
}

export function chooseColors(chosen: Colors): void {
	// The same as when the app starts the next time.
	colors = parseColors(JSON.stringify(chosen));
	store(COLORS_KEY, JSON.stringify(colors));
	apply();
}

/**
 * Applies the look now and whenever the system's setting or another tab changes it. Returns what
 * ends that.
 */
export function followTheme(): () => void {
	const read = () => {
		appearance = chosenAppearance();
		colors = parseColors(stored(COLORS_KEY));
		apply();
	};
	const ended = new AbortController();
	const { signal } = ended;
	read();
	system().addEventListener("change", apply, { signal });
	window.addEventListener(
		"storage",
		(e) => {
			if (e.key === null || e.key === APPEARANCE_KEY || e.key === COLORS_KEY) read();
		},
		{ signal },
	);
	return () => ended.abort();
}
