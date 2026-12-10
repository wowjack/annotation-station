/**
 * Light or dark (web/ARCHITECTURE.md §11): the system's setting, unless the user chose one
 * in this browser. The `dark` class on the root element is what the styles look at.
 */
export type Theme = "system" | "light" | "dark";

const KEY = "annotation-station/theme";
const system = () => window.matchMedia("(prefers-color-scheme: dark)");

export function chosenTheme(): Theme {
	try {
		const stored = localStorage.getItem(KEY);
		return stored === "light" || stored === "dark" ? stored : "system";
	} catch {
		return "system";
	}
}

function apply(): void {
	const theme = chosenTheme();
	const dark = theme === "dark" || (theme === "system" && system().matches);
	document.documentElement.classList.toggle("dark", dark);
}

export function chooseTheme(theme: Theme): void {
	try {
		if (theme === "system") localStorage.removeItem(KEY);
		else localStorage.setItem(KEY, theme);
	} catch {
		// Storage refused: the system's setting stays in use.
	}
	apply();
}

/** Applies the theme now and whenever the system's setting or another tab changes it. */
export function followTheme(): void {
	apply();
	system().addEventListener("change", apply);
	window.addEventListener("storage", (e) => {
		if (e.key === KEY) apply();
	});
}
