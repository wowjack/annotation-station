/**
 * How the app looks in this browser (web/ARCHITECTURE.md §11): light or dark, the system's
 * setting unless the user chose one, and the colors. The `dark` class on the root element and the
 * color tokens on it are what the styles look at.
 */
import { type Colors, type FourColors, tokens } from "./palette";

export type Appearance = "system" | "light" | "dark";

export const THEMES: { name: string; colors: FourColors }[] = [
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

const DEFAULT: Colors = {
	theme: ["#222831", "#393e46", "#948979", "#dfd0b8"],
	accent: "#00adb5",
};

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

/** Checks what was stored: it ends up in the page's styles. */
export function parseColors(stored: string | null): Colors {
	try {
		const { theme, accent } = JSON.parse(stored ?? "{}");
		return {
			theme:
				Array.isArray(theme) && theme.length === 4 && theme.every(isColor)
					? (theme as FourColors)
					: DEFAULT.theme,
			accent: isColor(accent) ? accent : DEFAULT.accent,
		};
	} catch {
		return DEFAULT;
	}
}

function stored(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

function store(key: string, value: string | null): void {
	try {
		if (value === null) localStorage.removeItem(key);
		else localStorage.setItem(key, value);
	} catch {
		// Storage refused: the choice lasts until the page is closed.
	}
}

function chosenAppearance(): Appearance {
	const value = stored(APPEARANCE_KEY);
	return value === "light" || value === "dark" ? value : "system";
}

let appearance: Appearance = "system";
let colors: Colors = DEFAULT;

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
	colors = chosen;
	store(COLORS_KEY, JSON.stringify(chosen));
	apply();
}

/** Applies the look now and whenever the system's setting or another tab changes it. */
export function followTheme(): void {
	const read = () => {
		appearance = chosenAppearance();
		colors = parseColors(stored(COLORS_KEY));
		apply();
	};
	read();
	system().addEventListener("change", apply);
	window.addEventListener("storage", (e) => {
		if (e.key === null || e.key === APPEARANCE_KEY || e.key === COLORS_KEY) read();
	});
}
