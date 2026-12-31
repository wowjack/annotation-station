/**
 * Every color of the app from five (web/ARCHITECTURE.md §11): four theme colors, from the
 * darkest to the lightest, and an accent. In the dark the darkest is the background and the
 * lightest the text; in the light it is the other way round. A color that would leave text hard
 * to read (WCAG AA) is moved just as far as needed, so any five colors give a usable app.
 */
export type FourColors = [string, string, string, string];

export interface Colors {
	theme: FourColors;
	accent: string;
}

const BLACK = "#000000";
const WHITE = "#ffffff";
/** What text needs against its background (WCAG AA), with a little room for rounding. */
const TEXT = 4.6;
/** What controls need (WCAG 1.4.11). */
const CONTROL = 3;

/** Red, green and blue of `#rrggbb`, from 0 to 255; an error for anything else. */
function channels(color: string): [number, number, number] {
	const found = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
	if (!found) throw new Error(`not a color: ${JSON.stringify(color)}`);
	return found.slice(1).map((c) => Number.parseInt(c, 16)) as [number, number, number];
}

/** WCAG relative luminance of `#rrggbb`, from 0 to 1. */
export function luminance(color: string): number {
	const [r, g, b] = channels(color).map((channel) => {
		const c = channel / 255;
		return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	}) as [number, number, number];
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio, from 1 to 21. */
export function contrast(a: string, b: string): number {
	const [x, y] = [luminance(a), luminance(b)];
	return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** `a` with `share` (0 to 1) of `b` in it, like `color-mix(in srgb, …)`. */
export function mix(a: string, b: string, share: number): string {
	const other = channels(b);
	return `#${channels(a)
		.map((c, i) => Math.round(c + ((other[i] as number) - c) * share))
		.map((c) => c.toString(16).padStart(2, "0"))
		.join("")}`;
}

/** Black or white, whichever is easier to read on this background. */
export function textOn(background: string): string {
	return contrast(background, BLACK) > contrast(background, WHITE) ? BLACK : WHITE;
}

/** `color`, moved toward another one only until it is good enough. */
function firstMoved(color: string, toward: string, enough: (c: string) => boolean): string {
	for (let share = 0; share < 1; share += 0.04) {
		const candidate = mix(color, toward, share);
		if (enough(candidate)) return candidate;
	}
	return toward;
}

/** The same until it has this contrast with all of `against`. */
const moved = (color: string, toward: string, against: string[], ratio: number): string =>
	firstMoved(color, toward, (c) => against.every((other) => contrast(c, other) >= ratio));

/** The value of every color token in app.css, by name. */
export function tokens({ theme, accent }: Colors, dark: boolean): Record<string, string> {
	const [c1, c2, c3, c4] = [...theme].sort((a, b) => luminance(a) - luminance(b)) as FourColors;
	const background = dark ? moved(c1, BLACK, [WHITE], 11) : moved(c4, WHITE, [BLACK], 11);
	// What is pointed at, pressed or set apart.
	const surface = dark ? moved(c2, background, [WHITE], 6.5) : mix(background, c3, 0.15);
	const card = dark ? mix(background, surface, 0.4) : mix(background, WHITE, 0.5);
	// The syntax colors are made for a white or nearly black page.
	const code = dark ? moved(background, BLACK, ["#ff9492"], 7) : WHITE;
	const tinted = [
		mix(background, "#f59e0b", 0.1), // rows that differ, in Compare
		mix(code, "#22c55e", dark ? 0.15 : 0.1), // added and removed lines
		mix(code, "#ef4444", dark ? 0.15 : 0.08),
	];
	const pages = [background, card, surface];

	const text = dark ? moved(c4, WHITE, pages, 5.5) : moved(c1, BLACK, pages, 7);
	const quiet = moved(dark ? c3 : mix(c2, c3, 0.5), text, [...pages, code, ...tinted], TEXT);
	const primary = moved(accent, text, pages, CONTROL);
	/**
	 * A color with a meaning, also on a faint area of itself, as on a "Delete" button. Such an area
	 * is never on a surface that is set apart, where red would have to be nearly white in the dark.
	 */
	const signal = (color: string) => {
		const readable = (c: string) =>
			[...pages, ...[background, card].map((page) => mix(page, c, 0.2))].every(
				(other) => contrast(c, other) >= TEXT,
			);
		return firstMoved(color, dark ? WHITE : BLACK, readable);
	};

	return {
		background,
		foreground: text,
		card,
		"card-foreground": text,
		popover: card,
		"popover-foreground": text,
		primary,
		"primary-foreground": textOn(primary),
		// Away from its text, which gets only easier to read.
		"primary-hover": mix(primary, textOn(textOn(primary)), 0.15),
		secondary: surface,
		"secondary-foreground": text,
		muted: surface,
		"muted-foreground": quiet,
		accent: surface,
		"accent-foreground": text,
		destructive: signal(dark ? "#ff6467" : "#c10007"),
		warning: signal(dark ? "#fbbf24" : "#92400e"),
		border: mix(surface, c3, dark ? 0.3 : 0.35),
		input: mix(surface, c3, dark ? 0.5 : 0.6),
		ring: primary,
		code,
	};
}
