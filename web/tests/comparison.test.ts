import { expect, test } from "vitest";
import { compareCodings, summarize } from "../src/lib/workspace/comparison";

const nameOf = (c: string) => c.toUpperCase();

test("a code is agreed on only if everyone who coded the unit applied it", () => {
	const c = compareCodings({ a: ["joy", "fear"], b: ["joy"], c: ["joy", "anger"] });
	expect(c.coders).toEqual(["a", "b", "c"]);
	expect(c.by.get("joy")).toEqual(["a", "b", "c"]);
	expect(c.by.get("fear")).toEqual(["a"]);
	expect([c.agreed, c.differing]).toEqual([1, 2]);
	expect(summarize(c, nameOf)).toBe("3 coders agree on 1 code and differ on 2.");
});

test("someone who has not coded the unit neither agrees nor disagrees", () => {
	const c = compareCodings({ a: ["joy"], b: ["joy"], c: [] });
	expect(c.coders).toEqual(["a", "b"]);
	expect(summarize(c, nameOf)).toBe("All 2 coders agree on 1 code.");
});

test("with fewer than two codings there is nothing to compare", () => {
	expect(summarize(compareCodings({}), nameOf)).toBe("Nobody has coded this unit yet.");
	expect(summarize(compareCodings({ a: ["joy"] }), nameOf)).toBe(
		"Only A has coded this unit so far: nothing to compare.",
	);
});
