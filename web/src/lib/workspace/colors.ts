import { textOn } from "$lib/palette";

/** Stands in for the color of a code that has none, where a filled area means something. */
const UNCOLORED = "#77767b";

/** A filled background in a code's color, with readable text: applied by me. */
export function solid(color: string | null): string {
	const background = color ?? UNCOLORED;
	return `background-color: ${background}; color: ${textOn(background)}`;
}

/** How much of a code's color is in a pale background: names stay readable on it. */
export const PALE = 0.3;

/** A pale background in a code's color: applied by somebody else. */
export function pale(color: string | null): string {
	return `background-color: color-mix(in srgb, ${color ?? UNCOLORED} ${PALE * 100}%, var(--background))`;
}
