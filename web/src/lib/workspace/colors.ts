/** A readable text color for a chip with this background (`#rrggbb`). */
export function textOn(background: string | null): string {
	if (!background) return "var(--foreground)";
	const channel = (i: number) => {
		const c = Number.parseInt(background.slice(i, i + 2), 16) / 255;
		return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	};
	const luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
	// Pick whichever of black and white contrasts more (WCAG relative luminance).
	return (luminance + 0.05) / 0.05 > 1.05 / (luminance + 0.05) ? "#000000" : "#ffffff";
}
