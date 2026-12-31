// The small modules that everything else stands on.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Setup } from "$lib/core/types";
import { download } from "$lib/download";
import { isNotFound, messageOf } from "$lib/errors";
import { focusLost, goOnHere } from "$lib/keys";
import { entropy, now, today } from "$lib/session/entropy";
import { setupInWords } from "$lib/setup-words";
import { canKeepProjects, mayDeleteStoredData } from "$lib/storage/capabilities";
import { count, duration, moment } from "$lib/text";
import { installDefaultPolicy } from "$lib/trusted-types";
import { type Remembered, remember, remembered } from "$lib/workspace/remembered";
import { newBrowser, refuseLocalStorage, saved } from "./browser";
import { bytes } from "./wasm";

beforeEach(() => {
	newBrowser();
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

describe("whether the browser can keep projects", () => {
	const withWritable = class {
		createWritable() {}
	};

	it("is so if it has the file system, and lets the app use it", async () => {
		vi.stubGlobal("FileSystemFileHandle", withWritable);
		expect(await canKeepProjects()).toBe(true);
	});

	it.each([
		["has no such files at all", undefined, true],
		["can only write them in a worker", class {}, true],
		["refuses it in a private window", withWritable, false],
	])("is not so if it %s", async (_, handle, allowed) => {
		vi.stubGlobal("FileSystemFileHandle", handle);
		if (!allowed)
			vi.spyOn(navigator.storage, "getDirectory").mockRejectedValue(
				new DOMException("no", "SecurityError"),
			);
		expect(await canKeepProjects()).toBe(false);
	});

	it("is not so if there is no storage", async () => {
		vi.stubGlobal("FileSystemFileHandle", withWritable);
		vi.stubGlobal("navigator", {});
		expect(await canKeepProjects()).toBe(false);
	});

	const webkit = "AppleWebKit/605.1.15 (KHTML, like Gecko)";
	const blink = "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0";
	it.each([
		["Safari", `Mozilla/5.0 (Macintosh) ${webkit} Version/26.4 Safari/605.1.15`, true],
		[
			"Safari on iOS",
			`Mozilla/5.0 (iPhone) ${webkit} Version/26.4 Mobile/15E148 Safari/604.1`,
			true,
		],
		[
			"Chrome on iOS",
			`Mozilla/5.0 (iPhone) ${webkit} CriOS/147.0 Mobile/15E148 Safari/604.1`,
			true,
		],
		["Firefox on iOS", `Mozilla/5.0 (iPad) ${webkit} FxiOS/148.0 Mobile/15E148 Safari/605.1`, true],
		["Edge on iOS", `Mozilla/5.0 (iPhone) ${webkit} EdgiOS/147.0 Mobile/15E148 Safari/604.1`, true],
		["Chrome", `Mozilla/5.0 (X11) ${blink} Safari/537.36`, false],
		["Chrome on Android", `Mozilla/5.0 (Linux; Android 16) ${blink} Mobile Safari/537.36`, false],
		["Edge", `Mozilla/5.0 (Windows NT 10.0) ${blink} Safari/537.36 Edg/147.0.0.0`, false],
		["Opera", `Mozilla/5.0 (X11) ${blink} Safari/537.36 OPR/120.0`, false],
		["Firefox", "Mozilla/5.0 (X11; rv:148.0) Gecko/20100101 Firefox/148.0", false],
		["nothing", "", false],
	])("may be over after a week in Safari's engine: %s", (_, userAgent, may) => {
		expect(mayDeleteStoredData(userAgent)).toBe(may);
	});
});

describe("the policy for Trusted Types", () => {
	it("is the default one, and passes only what `passHtml` does", () => {
		const createPolicy = vi.fn();
		Object.assign(window, { trustedTypes: { createPolicy } });
		installDefaultPolicy();
		expect(createPolicy).toHaveBeenCalledExactlyOnceWith("default", {
			createHTML: expect.any(Function),
		});
		const { createHTML } = createPolicy.mock.calls[0]?.[1] ?? {};
		expect(createHTML("<b>x</b>")).toBeNull();
		expect(createHTML("*{cursor: ew-resize!important;}")).not.toBeNull();
	});

	it("is not needed where the browser has none", () => {
		expect(() => installDefaultPolicy()).not.toThrow();
	});
});

describe("the focus", () => {
	const element = () => ({
		tabIndex: 0,
		classList: { add: vi.fn() },
		focus: vi.fn(),
	});
	const focused = (active: unknown) => {
		const body = {};
		Object.assign(document, { body, activeElement: active === "body" ? body : active });
	};

	it.each([["body"], [null]])("is lost if it is on %s, and goes on in what comes", (active) => {
		focused(active);
		expect(focusLost()).toBe(true);
		const title = element();
		goOnHere(title as unknown as HTMLElement);
		expect(title.focus).toHaveBeenCalledOnce();
		expect(title.tabIndex).toBe(-1);
	});

	it("stays where it is if something has it", () => {
		focused({});
		expect(focusLost()).toBe(false);
		const title = element();
		goOnHere(title as unknown as HTMLElement);
		expect(title.focus).not.toHaveBeenCalled();
	});
});

describe("words", () => {
	it("count", () => {
		expect([0, 1, 2].map((n) => count(n, "unit"))).toEqual(["0 units", "1 unit", "2 units"]);
		expect([1, 2].map((n) => count(n, "copy", "copies"))).toEqual(["1 copy", "2 copies"]);
		const minutes = [1, 5, 29.6, 89, 90, 150, 3000];
		expect(minutes.map((n) => duration(n * 60_000))).toEqual([
			"1 minute",
			"5 minutes",
			"30 minutes",
			"89 minutes",
			"2 hours",
			"3 hours",
			"50 hours",
		]);
	});

	it("tell a moment to the minute", () => {
		const at = new Date(2026, 11, 28, 9, 5, 42);
		expect(moment(at.getTime())).toBe(
			at.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }),
		);
		expect(moment(at.getTime())).toMatch(/2026.*0?9.05/);
		expect(moment(at.getTime())).not.toContain("42");
	});

	const setup: Setup = {
		group_by: ["person", "task"],
		order: {
			kind: "sorted",
			keys: [
				{ field: "at", descending: true },
				{ field: "id", descending: false },
			],
		},
		show: [
			{ field: "text", renderer: "text", options: {}, table: true },
			{ field: "code", renderer: "code", options: { language: "rust" }, table: false },
			{ field: "new", renderer: "sparkle", options: {}, table: true },
		],
		codes: { field: "label", separator: ";", label: "Suggested", names: {} },
		layout: "focus",
		page_size: 10,
		filters: [],
	} as unknown as Setup;

	it("say what the columns are for", () => {
		const says = (part: Parameters<typeof setupInWords>[0], but = {}, filters: string[] = []) =>
			setupInWords(part, { ...setup, ...but }, filters);
		expect(says("group_by")).toBe("person, then task");
		expect(says("group_by", { group_by: [] })).toBe("nothing");
		expect(says("order")).toBe("at (descending), id");
		expect(says("order", { order: { kind: "source" } })).toBe("as imported");
		expect(says("order", { order: { kind: "random", seed: 1 } })).toBe("shuffled");
		expect(says("show")).toBe("text, code (code, rust; not in tables), new (sparkle)");
		expect(says("codes")).toBe('label, as "Suggested"');
		expect(says("codes", { codes: null })).toBe("none");
		expect(says("layout")).toBe("one at a time");
		expect(says("page_size")).toBe("10");
		expect(says("filters")).toBe("every unit");
		expect(says("filters", {}, ["not coded", "flagged"])).toBe("units where: not coded; flagged");
	});
});

describe("what an exception says", () => {
	it("is never nothing", () => {
		for (const [thrown, said] of [
			[new Error("why"), "why"],
			[new TypeError(""), "TypeError"],
			[new DOMException("", "QuotaExceededError"), "QuotaExceededError"],
			["a text", "a text"],
			[null, "null"],
			[undefined, "undefined"],
		] as const)
			expect(messageOf(thrown)).toBe(said);
	});

	it("tells that something is not there from everything else", () => {
		expect(isNotFound(new DOMException("x", "NotFoundError"))).toBe(true);
		for (const other of [
			new DOMException("x", "NotAllowedError"),
			new Error("NotFoundError"),
			null,
		])
			expect(isNotFound(other)).toBe(false);
	});
});

describe("a download", () => {
	it("is a file with its name and type, for as long as the browser may read it", async () => {
		vi.useFakeTimers();
		download({ name: "codes.csv", mime: "text/csv", bytes: bytes("a,b") });
		const [file] = saved;
		expect([file?.name, file?.blob.type, await file?.blob.text()]).toEqual([
			"codes.csv",
			"text/csv",
			"a,b",
		]);
		const revoked = vi.spyOn(URL, "revokeObjectURL");
		vi.advanceTimersByTime(59_999);
		expect(revoked).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(revoked).toHaveBeenCalledExactlyOnceWith(file?.address);
		revoked.mockRestore();
	});
});

describe("what the core does not obtain itself", () => {
	it("is the time and the day here", () => {
		vi.useFakeTimers({ now: new Date(2027, 0, 5, 0, 0, 1) });
		expect(now()).toBe(new Date(2027, 0, 5, 0, 0, 1).getTime());
		expect(today()).toBe("2027-01-05");
		vi.setSystemTime(new Date(2026, 11, 31, 23, 59, 59));
		expect(today()).toBe("2026-12-31");
	});

	it("is 16 bytes that are not the same twice", () => {
		const some = Array.from({ length: 50 }, () => entropy());
		expect(some.every((e) => e instanceof Uint8Array && e.length === 16)).toBe(true);
		expect(new Set(some.map(String)).size).toBe(50);
	});
});

describe("the place that is remembered", () => {
	const nothing: Remembered = {
		position: null,
		layout: null,
		groups: null,
		sideBySide: null,
		fullCode: false,
	};
	const key = "annotation-station/workspace/p";

	it("comes back as it was, for each project", () => {
		const place: Remembered = {
			position: 0,
			layout: "table",
			groups: [1, 0],
			sideBySide: false,
			fullCode: true,
		};
		expect(remembered("p")).toEqual(nothing);
		remember("p", place);
		expect(remembered("p")).toEqual(place);
		expect(remembered("q")).toEqual(nothing);
	});

	it("is only as much of it as makes sense", () => {
		for (const damaged of ["", "{", "null", "7", '"x"', "[]"]) {
			localStorage.setItem(key, damaged);
			expect(remembered("p"), damaged).toEqual(nothing);
		}
		for (const [position, groups] of [
			[-1, [0.5]],
			[1.5, ["0"]],
			["3", "01"],
			[1e300, [-1]],
			[null, {}],
		]) {
			const stored = { position, groups, layout: "grid", sideBySide: "yes", fullCode: 1 };
			localStorage.setItem(key, JSON.stringify(stored));
			expect(remembered("p"), String(position)).toEqual(nothing);
		}
		localStorage.setItem(key, '{"layout":"list","position":-4}');
		expect(remembered("p")).toEqual({ ...nothing, layout: "list" });
	});

	it("is nowhere if the browser refuses it", () => {
		refuseLocalStorage();
		remember("p", { ...nothing, position: 3 });
		expect(remembered("p")).toEqual(nothing);
	});
});
