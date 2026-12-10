import { expect, it } from "vitest";
import { passHtml } from "$lib/trusted-types";

it("passes paneforge's cursor rules and nothing else", () => {
	for (const cursor of ["ew", "w", "e", "ns", "n", "s"]) {
		const rule = `*{cursor: ${cursor}-resize!important;}`;
		expect(passHtml(rule)).toBe(rule);
	}
	for (const no of [
		"",
		"<img src=x onerror=alert(1)>",
		"*{cursor: ew-resize!important;}</style><script>x</script>",
		"*{cursor: url(https://example.invalid)!important;}",
		"*{cursor: ew-resize!important;}\n*{color: red}",
	])
		expect(passHtml(no)).toBeNull();
});
