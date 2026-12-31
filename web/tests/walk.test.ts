// Going through the units (web/ARCHITECTURE.md §6.2), with the real core.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { Setup } from "$lib/core/types";
import { AppSession } from "$lib/session/app-session.svelte";
import { addProject } from "$lib/session/projects";
import { WorkspaceState } from "$lib/workspace/state.svelte";
import { newBrowser, newProject } from "./browser";
import { loadCore } from "./wasm";

beforeAll(loadCore);
beforeEach(() => {
	newBrowser();
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

/** Alex at work on this many units, called r2 and so on after their rows, on pages of ten. */
async function alexWith(units: number, setup: Partial<Setup> = {}): Promise<WorkspaceState> {
	const rows = Array.from({ length: units }, (_, i) => `${i % 2 ? "even" : "odd"} ${i + 2}`);
	const project = await addProject(newProject(`text\n${rows.join("\n")}\n`));
	const app = await AppSession.begin(project, { kind: "new", name: "Alex" });
	app.execute({ command: "create_node", kind: "code", name: "Joy" });
	const now = app.query({ query: "project" }).setup;
	app.execute({
		command: "put_setup",
		setup: { ...now, layout: "list", page_size: 10, ...setup },
	});
	return new WorkspaceState(app);
}

const joy = (ws: WorkspaceState) => ws.codebook.tree[0]?.id ?? "";
function code(ws: WorkspaceState, ids: string[], on = true) {
	const change = on ? { add: [joy(ws)], remove: [] } : { add: [], remove: [joy(ws)] };
	expect(
		ws.execute({ command: "set_codes", units: ids, ...change }),
		ws.error ?? "",
	).not.toBeNull();
}
/** The ids of the rows from one to another. */
const rows = (from: number, to: number) =>
	Array.from({ length: to - from + 1 }, (_, i) => `r${from + i}`);
const uncoded = { kind: "coded", by: "me", coded: false } as const;

describe("turning the page", () => {
	it("leaves out what no longer matches, and misses nothing", async () => {
		const ws = await alexWith(35);
		ws.walk.setFilters([uncoded]);
		expect(ws.walk.pageUnits()).toEqual(rows(2, 11));
		code(ws, rows(2, 6));
		// They stay until the page is turned.
		expect(ws.walk.pageUnits()).toEqual(rows(2, 11));
		ws.walk.turn(1);
		expect(ws.walk.pageUnits()).toEqual(expect.arrayContaining(rows(12, 16)));
		const seen = new Set(ws.walk.pageUnits());
		for (let i = 0; i < 5; i++) {
			ws.walk.turn(1);
			for (const unit of ws.walk.pageUnits()) seen.add(unit);
		}
		expect([...rows(12, 36)].filter((unit) => !seen.has(unit))).toEqual([]);
	});

	it("goes on where one is if units before that match again", async () => {
		const ws = await alexWith(35);
		code(ws, rows(2, 11));
		ws.walk.setFilters([uncoded]);
		ws.walk.turn(1);
		expect(ws.walk.pageUnits()).toEqual(rows(22, 31));
		// All of the page is coded, and some that were coded are not any more. Now the next page
		// begins with one of those that were coded just now.
		code(ws, rows(22, 31));
		code(ws, rows(2, 6), false);
		expect(ws.walk.pageUnits()).toContain("r22");
		ws.walk.turn(1);
		expect(ws.walk.pageUnits()).toContain("r32");
		expect(ws.walk.result.page?.page).toBe(1);
	});

	it("goes back by one page", async () => {
		const ws = await alexWith(35);
		ws.walk.goToPosition(25);
		expect(ws.walk.pageUnits()).toEqual(rows(22, 31));
		ws.walk.turn(-1);
		expect(ws.walk.pageUnits()).toEqual(rows(12, 21));
		ws.walk.turn(-1);
		ws.walk.turn(-1);
		expect(ws.walk.pageUnits()).toEqual(rows(2, 11));
	});

	it("goes to the end if nothing after this matches any more", async () => {
		const ws = await alexWith(15);
		ws.walk.setFilters([uncoded]);
		code(ws, rows(12, 16));
		ws.walk.turn(1);
		expect(ws.walk.pageUnits()).toEqual(rows(2, 11));
	});
});

describe("a place", () => {
	it("after the last unit is the last unit", async () => {
		const ws = await alexWith(15);
		ws.walk.goToPosition(400);
		expect(ws.walk.pageUnits()).toEqual(rows(12, 16));
		expect(ws.walk.activeUnit).toBe("r16");
		const asked = vi.spyOn(ws.app, "query");
		void ws.walk.result;
		code(ws, ["r12"]);
		void ws.walk.result;
		const pages = asked.mock.calls.filter(([query]) => query.query === "page");
		expect(pages.length).toBeLessThanOrEqual(2);
	});

	it("is the first unit if nothing is shown", async () => {
		const ws = await alexWith(3);
		ws.walk.setSearch("nowhere");
		expect([ws.walk.pageUnits(), ws.walk.activeUnit, ws.walk.shownUnit]).toEqual([[], null, null]);
		ws.walk.showAll();
		expect(ws.walk.shownUnit?.id).toBe("r2");
	});

	it("is what comes next once units are left out", async () => {
		const ws = await alexWith(12);
		ws.walk.goToPosition(4);
		for (const unit of ["r6", "r7"]) ws.toggleSelected(unit, false);
		ws.walk.goToPosition(4);
		ws.leaveOut({ kind: "units", units: ["r6", "r7"] });
		expect([ws.walk.activeUnit, ws.selection.size]).toEqual(["r8", 0]);
		// Also where only some are shown, of which one was coded since the page was turned to.
		ws.walk.setFilters([uncoded]);
		ws.walk.goToPosition(9);
		expect(ws.walk.activeUnit).toBe("r13");
		code(ws, ["r2"]);
		ws.leaveOut({ kind: "units", units: ["r13"] });
		expect(ws.walk.activeUnit).toBe("r12");
	});
});

describe("the search field", () => {
	const alexTypes = async () => {
		const ws = await alexWith(15);
		vi.useFakeTimers();
		return ws;
	};
	const shows = ({ walk }: WorkspaceState) => [walk.typed, walk.search, walk.result.page?.total];

	it("is searched for a moment after the last key", async () => {
		const ws = await alexTypes();
		for (const typed of ["e", "ev", "even"]) {
			ws.walk.type(typed);
			vi.advanceTimersByTime(199);
			expect(shows(ws)).toEqual([typed, "", 15]);
		}
		vi.advanceTimersByTime(1);
		expect(shows(ws)).toEqual(["even", "even", 7]);
	});

	it.each<[string, (ws: WorkspaceState) => void]>([
		["Escape", (ws) => ws.walk.setSearch("")],
		["Show all", (ws) => ws.walk.showAll()],
		["a list of units to show", (ws) => ws.walk.showOnly({ kind: "flagged", by: "me" })],
	])("stays empty after %s, whatever was typed just before", async (_, clear) => {
		const ws = await alexTypes();
		ws.walk.type("even");
		clear(ws);
		vi.runAllTimers();
		expect([ws.walk.typed, ws.walk.search]).toEqual(["", ""]);
	});

	it("asks nothing of a project that was closed while one typed", async () => {
		const ws = await alexTypes();
		ws.walk.type("even");
		ws.walk.stopTyping();
		await ws.app.close();
		const asked = vi.spyOn(ws.app, "query");
		vi.runAllTimers();
		expect(asked).not.toHaveBeenCalled();
		expect(ws.walk.typed).toBe("");
	});
});
