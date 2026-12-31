import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

/**
 * What turns a string into HTML or code (SECURITY.md §6.3). None of it may be in the web app. A
 * name is enough, wherever it stands: also `el["innerHTML"]`, a comment, or what a library offers.
 */
const SINKS: Record<string, RegExp> = {
	"HTML in a template": /\{\s*@html\b/,
	"HTML from a string": /\b(inner|outer)HTML\b|\binsertAdjacentHTML\b|\bsetHTML(Unsafe)?\b/,
	"a parser of HTML": /\bDOMParser\b|\bparseFromString\b|\bparseHTML(Unsafe)?\b/,
	"a document or fragment from a string":
		/\bcreateContextualFragment\b|\bcreateHTMLDocument\b|\bdocument\s*\.\s*write(ln)?\b|\bsrcdoc\b/,
	"code from a string": /(?<!unsafe-)\beval\b|\bFunction\s*\(|\bnew\s+Function\b/,
	"a timer with a string": /\bset(Timeout|Interval)\s*\(\s*["'`]/,
	"a script as an address": /["'`]\s*javascript:/i,
	"HTML from Shiki": /\bcodeToHtml\b/,
};

const sinksIn = (text: string) =>
	Object.entries(SINKS).flatMap(([what, pattern]) => (pattern.test(text) ? [what] : []));

const web = join(import.meta.dirname, "..");
/** Everything that we write and the browser gets. `pkg` is what wasm-bindgen makes. */
const sources = readdirSync(join(web, "src"), { recursive: true, encoding: "utf8" })
	.filter((path) => /\.(svelte|ts|js|html|css)$/.test(path) && !path.startsWith("lib/core/pkg/"))
	.map((path) => join("src", path))
	.concat("index.html");

describe("HTML and code from strings", () => {
	it("is nowhere in the web app", () => {
		expect(sources.length).toBeGreaterThan(150);
		const found = sources.flatMap((path) =>
			readFileSync(join(web, path), "utf8")
				.split("\n")
				.flatMap((line, i) => sinksIn(line).map((what) => `${path}:${i + 1}: ${what}`)),
		);
		expect(found).toEqual([]);
	});

	it.each([
		"{@html text}",
		"{ @html text}",
		"el.innerHTML = text",
		'el["outerHTML"] = text',
		"el.insertAdjacentHTML('beforeend', text)",
		"el.setHTMLUnsafe(text)",
		"new DOMParser()",
		"parser.parseFromString(text, 'text/html')",
		"Document.parseHTMLUnsafe(text)",
		"range.createContextualFragment(text)",
		"document.implementation.createHTMLDocument()",
		"document.write(text)",
		"document . writeln(text)",
		'<iframe srcdoc="x">',
		"eval(text)",
		"eval (text)",
		"(0, eval)(text)",
		"window.eval(text)",
		"new Function(text)",
		"new  Function (text)",
		"Function(text)()",
		'setTimeout("run()", 1)',
		'<a href="javascript:run()">',
		"location.href = `JavaScript:run()`",
		"highlighter.codeToHtml(text)",
	])("would be found in %s", (text) => expect(sinksIn(text)).not.toEqual([]));

	it.each([
		"script-src 'self' 'wasm-unsafe-eval'",
		'javascript: () => import("shiki/langs/javascript.mjs"),',
		"setTimeout(() => run(), 1)",
		"function evaluate() {}",
		"{@const text = html}",
	])("is not in %s", (text) => expect(sinksIn(text)).toEqual([]));
});
