/**
 * Colors for a code value, arriving after the value is first drawn plain. Used by the
 * `code` and `diff-prev` renderers inside their components.
 */
import { messageOf } from "$lib/errors";
import { type Language, MAX_HIGHLIGHT_CHARS } from "./languages";
import type { Token } from "./shiki";

/** The lines of a value as the code renderers number them: split at `\n` or `\r\n`, with
 * no empty line after a final newline (the same rule as the core's diff). */
export function splitLines(value: string): string[] {
	if (value === "") return [];
	const lines = value.split(/\r?\n/);
	if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
	return lines;
}

export class Highlight {
	/** The colored lines, once ready; `null` while plain. */
	lines = $state<Token[][] | null>(null);
	/** Why there are no colors, when that is worth saying. */
	note = $state<string | null>(null);

	constructor(input: () => { code: string; language: Language }) {
		$effect(() => {
			const { code, language } = input();
			this.lines = null;
			this.note = null;
			if (language === "plain" || code === "") return;
			if (code.length > MAX_HIGHLIGHT_CHARS) {
				this.note = "Too long to color.";
				return;
			}
			let current = true;
			import("./shiki")
				.then(({ tokenize }) => tokenize(code, language))
				.then((lines) => {
					if (!current) return;
					// Shiki splits lines as `splitLines` does (plus a last empty line after a
					// final newline); if that ever differs, colors would land on the wrong lines.
					const expected = code.split(/\r?\n/).length;
					if (lines.length === expected) this.lines = lines;
					else this.note = "Colors unavailable: the lines did not line up.";
				})
				.catch((e: unknown) => {
					if (current) this.note = `Colors unavailable: ${messageOf(e)}`;
				});
			return () => {
				current = false;
			};
		});
	}
}
