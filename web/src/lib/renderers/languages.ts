/**
 * The languages the code renderers offer (web/ARCHITECTURE.md §8.3). Kept apart from
 * `shiki.ts` so listing them in a form never loads Shiki.
 */
export const LANGUAGES = [
	{ id: "plain", label: "Plain text (no colors)" },
	{ id: "python", label: "Python" },
	{ id: "java", label: "Java" },
	{ id: "c", label: "C" },
	{ id: "cpp", label: "C++" },
	{ id: "csharp", label: "C#" },
	{ id: "javascript", label: "JavaScript" },
	{ id: "typescript", label: "TypeScript" },
	{ id: "go", label: "Go" },
	{ id: "rust", label: "Rust" },
	{ id: "r", label: "R" },
	{ id: "sql", label: "SQL" },
	{ id: "html", label: "HTML" },
	{ id: "css", label: "CSS" },
	{ id: "json", label: "JSON" },
	{ id: "bash", label: "Bash" },
	{ id: "markdown", label: "Markdown" },
] as const;

export type Language = (typeof LANGUAGES)[number]["id"];
export type Highlighted = Exclude<Language, "plain">;

/** Values larger than this are shown without colors, so a huge value cannot stall the page. */
export const MAX_HIGHLIGHT_CHARS = 200_000;
/** Lines this long, or longer, are left uncolored (Shiki's `tokenizeMaxLineLength`). */
export const MAX_HIGHLIGHT_LINE = 1_000;
