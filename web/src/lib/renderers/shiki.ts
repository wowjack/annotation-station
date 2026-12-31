/**
 * Syntax highlighting (web/ARCHITECTURE.md §8.3): one Shiki highlighter, created on first
 * use, with the JavaScript regex engine (no WASM) and each language loaded when
 * first needed. Only the code renderers import this module, and only dynamically, so a
 * project that never shows code never downloads Shiki.
 */
import { createHighlighterCore, type HighlighterCore } from "shiki/core";
import { createJavaScriptRegexEngine } from "shiki/engine/javascript";
import { type Highlighted, MAX_HIGHLIGHT_LINE } from "./languages";

/** A piece of a line and its color in the light and dark themes. */
export interface Token {
	content: string;
	light: string | undefined;
	dark: string | undefined;
}

// Adding a language: one line here and one in `languages.ts`.
const grammars: Record<Highlighted, () => Promise<unknown>> = {
	python: () => import("shiki/langs/python.mjs"),
	java: () => import("shiki/langs/java.mjs"),
	c: () => import("shiki/langs/c.mjs"),
	cpp: () => import("shiki/langs/cpp.mjs"),
	csharp: () => import("shiki/langs/csharp.mjs"),
	javascript: () => import("shiki/langs/javascript.mjs"),
	typescript: () => import("shiki/langs/typescript.mjs"),
	go: () => import("shiki/langs/go.mjs"),
	rust: () => import("shiki/langs/rust.mjs"),
	r: () => import("shiki/langs/r.mjs"),
	sql: () => import("shiki/langs/sql.mjs"),
	html: () => import("shiki/langs/html.mjs"),
	css: () => import("shiki/langs/css.mjs"),
	json: () => import("shiki/langs/json.mjs"),
	bash: () => import("shiki/langs/bash.mjs"),
	markdown: () => import("shiki/langs/markdown.mjs"),
};

/** Loads each thing once, however many ask for it at the same time, and again if that failed. */
function once<K, T>(load: (what: K) => Promise<T>): (what: K) => Promise<T> {
	const loaded = new Map<K, Promise<T>>();
	return (what) => {
		const found = loaded.get(what);
		if (found) return found;
		const loading = load(what);
		loaded.set(what, loading);
		loading.catch(() => loaded.delete(what));
		return loading;
	};
}

const shiki = once((_: "highlighter") =>
	createHighlighterCore({
		themes: [
			import("shiki/themes/github-light-high-contrast.mjs"),
			import("shiki/themes/github-dark-high-contrast.mjs"),
		],
		langs: [],
		engine: createJavaScriptRegexEngine(),
	}),
);

/** The highlighter, once it knows this language. */
const knowing = once(async (language: Highlighted): Promise<HighlighterCore> => {
	const [h, grammar] = await Promise.all([shiki("highlighter"), grammars[language]()]);
	// biome-ignore lint/suspicious/noExplicitAny: Shiki takes the grammar module as loaded
	await h.loadLanguage(grammar as any);
	return h;
});

/** The colored lines of `code`. */
export async function tokenize(code: string, language: Highlighted): Promise<Token[][]> {
	const h = await knowing(language);
	const { tokens } = h.codeToTokens(code, {
		lang: language,
		themes: { light: "github-light-high-contrast", dark: "github-dark-high-contrast" },
		tokenizeMaxLineLength: MAX_HIGHLIGHT_LINE,
	});
	return tokens.map((line) =>
		line.map((t) => ({
			content: t.content,
			light: t.htmlStyle?.color,
			dark: t.htmlStyle?.["--shiki-dark"],
		})),
	);
}
