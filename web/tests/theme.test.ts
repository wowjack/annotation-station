import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { newBrowser, refuseLocalStorage } from "./browser";

/** The setting of the system, which can change. */
class FakeSystem extends EventTarget {
	matches = false;
	set(dark: boolean) {
		this.matches = dark;
		this.dispatchEvent(new Event("change"));
	}
}

let system: FakeSystem;
/** What the root element of the page has: the colors, and whether it is dark. */
let look: { dark: boolean; tokens: Record<string, string>; applied: number };

beforeEach(() => {
	newBrowser();
	system = new FakeSystem();
	look = { dark: false, tokens: {}, applied: 0 };
	Object.assign(window, { matchMedia: () => system });
	Object.assign(document, {
		documentElement: {
			classList: {
				toggle(name: string, on: boolean) {
					expect(name).toBe("dark");
					look.dark = on;
					look.applied += 1;
				},
			},
			style: {
				setProperty(name: string, value: string) {
					look.tokens[name] = value;
				},
			},
		},
	});
	// The module remembers the look: each test starts the app anew.
	vi.resetModules();
});
afterEach(() => vi.unstubAllGlobals());

const start = () => import("$lib/theme");
/** Another tab stores something. */
function elsewhere(key: string | null, value?: string) {
	if (key !== null && value !== undefined) localStorage.setItem(key, value);
	window.dispatchEvent(Object.assign(new Event("storage"), { key }));
}

const PLUM = { theme: ["#352F44", "#5c5470", "#B9B4C7", "#faf0e6"], accent: "#EC4899" } as const;
const plum = {
	theme: PLUM.theme.map((c) => c.toLowerCase()),
	accent: PLUM.accent.toLowerCase(),
};

describe("light or dark", () => {
	it("is what the system says, until it is chosen", async () => {
		const { followTheme, chooseAppearance, currentAppearance } = await start();
		followTheme();
		expect([currentAppearance(), look.dark]).toEqual(["system", false]);
		system.set(true);
		expect(look.dark).toBe(true);
		chooseAppearance("light");
		expect(look.dark).toBe(false);
		system.set(false);
		system.set(true);
		expect(look.dark).toBe(false);
		expect({ ...localStorage }).toEqual({ "annotation-station/theme": "light" });
		chooseAppearance("system");
		expect(look.dark).toBe(true);
		expect({ ...localStorage }).toEqual({});
	});

	it("is remembered, and nothing but what can be chosen is believed", async () => {
		for (const [stored, dark] of [
			["dark", true],
			["light", false],
			["DARK", false],
			["", false],
		] as const) {
			vi.resetModules();
			localStorage.setItem("annotation-station/theme", stored);
			const { followTheme } = await start();
			followTheme();
			expect(look.dark, stored).toBe(dark);
		}
	});
});

describe("the colors", () => {
	it("are the same now as when the app starts the next time, however they are written", async () => {
		const first = await start();
		first.chooseColors({ theme: [...PLUM.theme], accent: PLUM.accent });
		expect(first.currentColors()).toEqual(plum);
		const now = { ...look.tokens };
		expect(now["--background"]).toMatch(/^#[0-9a-f]{6}$/);
		vi.resetModules();
		look.tokens = {};
		const { followTheme, currentColors } = await start();
		followTheme();
		expect(currentColors()).toEqual(plum);
		expect(look.tokens).toEqual(now);
	});

	it("are the usual ones instead of what is no color", async () => {
		const { chooseColors, currentColors } = await start();
		const usual = structuredClone(currentColors());
		chooseColors({ theme: ["red", "#000000", "#000000", "#000000"], accent: "#12345" });
		expect(currentColors()).toEqual(usual);
		expect(Object.values(look.tokens).join()).not.toContain("NaN");
	});

	it("apply even where the browser refuses to remember them", async () => {
		refuseLocalStorage();
		const { followTheme, chooseColors, chooseAppearance, currentColors } = await start();
		followTheme();
		chooseColors({ theme: [...PLUM.theme], accent: PLUM.accent });
		chooseAppearance("dark");
		expect([currentColors(), look.dark]).toEqual([plum, true]);
	});
});

it("follows what other tabs choose until it is ended", async () => {
	const { followTheme, currentColors } = await start();
	const end = followTheme();
	elsewhere("annotation-station/theme", "dark");
	expect(look.dark).toBe(true);
	elsewhere("annotation-station/colors", JSON.stringify(plum));
	expect(currentColors()).toEqual(plum);
	const { applied } = look;
	elsewhere("annotation-station/workspace/p", "{}");
	expect(look.applied).toBe(applied);
	// Everything is forgotten at once.
	localStorage.clear();
	elsewhere(null);
	expect([look.dark, currentColors().accent]).toEqual([false, "#00adb5"]);
	end();
	elsewhere("annotation-station/theme", "dark");
	system.set(true);
	expect(look.dark).toBe(false);
});
