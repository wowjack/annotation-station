/** What the merge viewer says, for changes that the core found (SPEC §3.8, §3.9). */
import { beforeAll, describe, expect, it } from "vitest";
import { ImportJob, Session } from "$lib/core";
import type { ChangeView } from "$lib/core/types/ChangeView";
import type { Command } from "$lib/core/types/Command";
import type { MergeItem } from "$lib/core/types/MergeItem";
import type { Work } from "$lib/core/types/Work";
import {
	type Coders,
	happened,
	heading,
	inWords,
	listed,
	makers,
	options,
	outcome,
	reason,
	title,
	whose,
} from "$lib/merge/words";
import { wholeProject } from "$lib/session/downloads";
import { newProject, T } from "./browser";
import { bytes, entropy, loadCore } from "./wasm";

beforeAll(loadCore);

const BOOK = "b_0000000000";
let now = T;
let seed = 10;

/** Two copies of a project that said the same after `before`, whose results it can use. */
class Pair {
	ana: Session;
	bo: Session;
	private readonly ids = new Map<string, string>();

	constructor(before: Command[] = []) {
		const ana = Session.open(newProject("who,text\nx,one\nx,two\ny,three\n"), T);
		this.join(ana, "Ana");
		this.ana = ana;
		this.did(ana, before);
		this.bo = Session.open(ana.files(), now);
		this.join(this.bo, "Bo");
	}

	private join(session: Session, name: string) {
		this.ids.set(name, session.setIdentity({ kind: "new", name }, ++now, entropy(++seed)));
	}

	/** Runs commands in which "$Joy" stands for the id of the code, group or coder called so. */
	did(session: Session, commands: Command[]): this {
		for (const command of commands) {
			const filled = JSON.stringify(command).replace(/\$(\w+)/g, (_, name) => this.id(name));
			const { created } = session.execute(JSON.parse(filled), ++now, entropy(++seed));
			const id = created[0];
			if (id) this.ids.set("name" in command ? String(command.name) : "last", id);
		}
		return this;
	}

	/** Adds the units of a table to somebody's copy. */
	adds(who: "ana" | "bo", table: string): this {
		const before = this[who];
		const job = new ImportJob();
		job.addFile("more.csv", bytes(table), 1);
		const how = { update: true, repeat: true };
		const files = job.addTo(before, "long-table", {}, how, ++now, entropy(++seed));
		job.free();
		this[who] = Session.open(files, now);
		const coder = this.id(who === "ana" ? "Ana" : "Bo");
		this[who].setIdentity({ kind: "existing", coder }, now, entropy(++seed));
		return this;
	}

	id(name: string): string {
		const id = this.ids.get(name);
		if (id === undefined) throw new Error(`nothing is called ${name}`);
		return id;
	}

	/** Ana takes in everything from Bo's file. */
	taken(): this {
		const zip = this.bo.export(wholeProject()).bytes;
		const incoming = this.ana.incoming(zip, { acts: [], notes: [] });
		const { files } = incoming.accept(++now, entropy(++seed));
		incoming.free();
		this.ana = Session.open(files, ++now);
		const who = { kind: "existing", coder: this.id("Ana") } as const;
		this.ana.setIdentity(who, now, entropy(++seed));
		return this;
	}

	/** What is new for Ana in Bo's file, which these are the names in. */
	news(): MergeItem[] {
		const zip = this.bo.export(wholeProject()).bytes;
		const incoming = this.ana.incoming(zip, { acts: [], notes: [] });
		const all = incoming.list({ show: "everything", section: null, by: null }, 0).items;
		incoming.free();
		return all;
	}

	/** Bo's changes, without that there is somebody new. */
	changes(): ChangeView[] {
		const changes = this.news().flatMap((item) => item.changes);
		return changes.filter((c) => c.change.about !== "coder");
	}

	get coders() {
		const names = new Map([...this.ids].map(([name, id]) => [id, name]));
		return { me: this.id("Ana"), name: (id: string) => names.get(id) ?? id };
	}
}

const group = (name: string, parent?: string): Command => ({
	command: "create_node",
	kind: "group",
	name,
	parent,
});
const code = (name: string, parent?: string, description?: string): Command => ({
	command: "create_node",
	kind: "code",
	name,
	parent,
	description,
});
const put = (unit: string, add: string[], remove: string[] = []): Command => ({
	command: "set_codes",
	units: [unit],
	add,
	remove,
});
const say = (unit: string, text: string): Command => ({
	command: "add_comment",
	on: { kind: "unit", unit },
	text,
});
const agree = (unit: string, codes: string[] | null): Command => ({
	command: "set_consensus",
	units: [unit],
	codes,
});

/** The only change that Bo's commands lead to. */
function change(before: Command[], bo: Command[], ana: Command[] = []): ChangeView & { of: Pair } {
	const pair = new Pair(before);
	const found = pair.did(pair.bo, bo).did(pair.ana, ana).changes();
	expect(found).toHaveLength(1);
	return { ...(found[0] as ChangeView), of: pair };
}

/** The labels to choose from, with what they mean. */
function choices(view: ChangeView & { of: Pair }): string[] {
	return options(view, view.of.coders).map(({ label, note }) =>
		note ? `${label}: ${note}` : label,
	);
}

const TREE = [group("Feelings"), code("Joy", "$Feelings"), code("Fear")];
const STAYS = "Leave out: It stays as it is in your copy.";

const NOBODY: Coders = { me: "", name: (id) => id };

/** What stands above a change and what happened, for each of Bo's changes. */
const told = (views: ChangeView[], coders = NOBODY) =>
	views.map((view) => [heading(view, coders), happened(view, coders)]);

describe("codes and groups", () => {
	const edit = (id: string, to: object) => ({ command: "edit_node", id, ...to }) as Command;
	const GLAD = [code("Joy", undefined, "Glad")];

	it.each<[string, Command[], Command, string]>([
		["Name", TREE, edit("$Joy", { name: "Bliss" }), 'renamed from "Joy" to "Bliss"'],
		["Description", TREE, edit("$Joy", { description: "Glad" }), "described"],
		["Description", GLAD, edit("$Joy", { description: "Happy" }), "described anew"],
		["Description", GLAD, edit("$Joy", { description: "" }), "description removed"],
		["Color", TREE, edit("$Joy", { color: "#112233" }), "recolored"],
		["Place", TREE, { command: "move_node", id: "$Joy" }, "moved to the top level"],
		[
			"Place",
			TREE,
			{ command: "move_node", id: "$Fear", parent: "$Feelings" },
			"moved to Feelings",
		],
		[
			"Merged into",
			TREE,
			{ command: "merge_node", from: "$Joy", into: "$Fear" },
			'merged into "Fear"',
		],
		["Deleted", TREE, { command: "delete_node", id: "$Fear" }, "deleted"],
		[
			"Order of the codes and groups in it",
			TREE,
			{ command: "move_node", id: "$Fear", before: "$Feelings" },
			"another order",
		],
	])("can change: %s", (above, before, command, what) => {
		const view = change(before, [command]);
		expect(told([view])).toEqual([[above, what]]);
		expect(reason(view)).toBeNull();
		expect(choices(view)).toEqual(["Take in", STAYS]);
	});

	it("can be new", () => {
		const pair = new Pair();
		const [, place, home] = pair.did(pair.bo, [group("Place"), code("Home", "$Place")]).news();
		expect(place && title(place)).toBe("Place");
		expect(told([place, home].flatMap((item) => item?.changes ?? []))).toEqual([
			["New group", "new group"],
			["New code", "new code"],
		]);
	});

	it("can be merged and deleted no more", () => {
		const gone = { command: "delete_node", id: "$Fear" } as const;
		const back = change([...TREE, gone], [{ command: "restore_node", id: "$Fear" }]);
		expect(told([back])).toEqual([["Restored", "restored"]]);
		const merged = { command: "merge_node", from: "$Joy", into: "$Fear" } as const;
		const apart = change([...TREE, merged], [{ command: "unmerge_node", id: "$Joy" }]);
		expect(told([apart])).toEqual([["Merged into", "not merged any more"]]);
	});
});

describe("codebooks", () => {
	it("says what happened to them", () => {
		const pair = new Pair([code("Joy"), { command: "create_codebook", name: "Old", from: BOOK }]);
		pair.did(pair.bo, [
			{ command: "rename_codebook", codebook: "$Old", name: "Older" },
			{ command: "create_codebook", name: "New", from: "$Old" },
			{ command: "lock_codebook", codebook: "$Old", locked: true },
		]);
		const items = pair.news().filter((item) => item.name !== "Bo");
		expect(items.map(title)).toEqual(["Older", "New"]);
		const views = items.flatMap((item) => item.changes);
		expect(told(views)).toEqual([
			["Locked", "locked"],
			["Name", 'renamed from "Old" to "Older"'],
			["New codebook with 1 code", "new codebook with 1 code"],
		]);
		const [, , made] = views as [ChangeView, ChangeView, ChangeView];
		expect(made.theirs && inWords(made.change, made.theirs)).toBe('1 code, a copy of "Older"');
		expect(options(made, pair.coders)[1]?.note).toBe("It goes to the deleted codebooks.");
	});

	it("says that a lock sets back what I changed", () => {
		const lock = { command: "lock_codebook", codebook: BOOK, locked: true } as const;
		const view = change(
			[code("Joy")],
			[lock],
			[{ command: "edit_node", id: "$Joy", name: "Bliss" }],
		);
		expect(reason(view)).toBe(
			'The lock sets the codebook back to what it was then. Your copy has since changed "Bliss".',
		);
		expect(choices(view)).toEqual(["Do not lock it", "Lock it"]);
	});
});

describe("work", () => {
	const JOY = [code("Joy"), code("Fear")];

	it("says what a new coder did", () => {
		const pair = new Pair(JOY);
		pair.did(pair.bo, [put("r2", ["$Joy"]), say("r2", "Is it?")]);
		const [bo] = pair.news();
		const view = bo?.changes[0] as ChangeView;
		expect(bo && title(bo)).toBe("Bo");
		expect(told([view])).toEqual([
			["New coder: 1 coding, 1 comment", "new coder: 1 coding, 1 comment"],
		]);
		expect(options(view, pair.coders)[1]?.note).toContain("Nothing they did will be shown");
	});

	it("says what became of codings, flags and comments", () => {
		const pair = new Pair(JOY);
		pair.did(pair.bo, [put("r2", ["$Joy"]), say("r2", "Is it?")]).taken();
		const comment = pair.id("last");
		pair.did(pair.bo, [
			put("r2", ["$Fear"]),
			put("r3", ["$Fear"]),
			{ command: "set_discuss", unit: "r4", on: true },
			{ command: "edit_comment", comment, text: "Is it, though?" },
		]);
		expect(told(pair.changes())).toEqual([
			["Codes and flag: changed", "changed"],
			["Codes and flag: new", "new"],
			["Codes and flag: new", "new"],
			["Comment: edited", "edited"],
		]);
		const [changed] = pair.changes() as [ChangeView];
		expect(options(changed, pair.coders)[1]?.note).toBe(
			"It will not be shown, counted or exported. You can bring it back later. What was there before does not come back.",
		);
		pair.did(pair.bo, [put("r2", [], ["$Joy", "$Fear"]), { command: "delete_comment", comment }]);
		const [away, , , gone] = pair.changes() as [ChangeView, ChangeView, ChangeView, ChangeView];
		expect(told([away, gone])).toEqual([
			["Codes and flag: taken away", "taken away"],
			["Comment: deleted", "deleted"],
		]);
		expect([away.fate.fate, gone.fate.fate]).toEqual(["shown", "shown"]);
	});

	it("says when somebody left out what another did, or brought it back", () => {
		const what: Work = { kind: "codings", coder: "$Ana", units: ["r2"] };
		const leave: Command = { command: "leave_out", what };
		const out = change([...JOY, put("r2", ["$Joy"])], [leave]);
		expect(told([out], out.of.coders)).toEqual([["Your coding left out", "your coding left out"]]);
		// To anybody else, it says whose it is.
		const { name } = out.of.coders;
		expect(told([out], { me: "", name })).toEqual([
			["Ana's coding left out", "Ana's coding left out"],
		]);
		expect(choices(out)).toEqual(["Take in", STAYS]);
		const back = change([...JOY, put("r2", ["$Joy"]), leave], [{ command: "bring_back", what }]);
		expect(told([back], back.of.coders)).toEqual([
			["Your coding brought back", "your coding brought back"],
		]);
		const comments: Work = { kind: "comments", coder: "$Ana", comments: ["$last"] };
		const hidden = change([say("r2", "Hm")], [{ command: "leave_out", what: comments }]);
		expect(told([hidden], hidden.of.coders)).toEqual([
			["Your comment left out", "your comment left out"],
		]);
	});

	it("says what was left out before and changed since", () => {
		const pair = new Pair(JOY);
		pair.did(pair.bo, [put("r2", ["$Joy"]), say("r2", "Is it?")]).taken();
		const comment = pair.id("last");
		pair.did(pair.ana, [
			{ command: "leave_out", what: { kind: "codings", coder: "$Bo", units: ["r2"] } },
			{ command: "leave_out", what: { kind: "comments", coder: "$Bo", comments: ["$last"] } },
		]);
		pair.did(pair.bo, [put("r2", ["$Fear"]), { command: "edit_comment", comment, text: "It is" }]);
		const views = pair.changes();
		expect(told(views)).toEqual([
			["Codes and flag: changed since it was left out", "changed since it was left out"],
			["Comment: edited since it was left out", "edited since it was left out"],
		]);
		expect(views.map(reason)).toEqual([null, null]);
	});

	it("says whether a coder was brought back or did more", () => {
		const what: Work = { kind: "coder", coder: "$Bo" };
		const pair = new Pair(JOY);
		pair.did(pair.bo, [put("r2", ["$Joy"]), { command: "leave_out", what }]).taken();
		const back = () => pair.news().flatMap((item) => item.changes);
		pair.did(pair.bo, [put("r3", ["$Joy"])]);
		expect(told(back())).toEqual([
			["More work since it was left out", "more work since it was left out"],
			["Codes and flag: new", "new"],
		]);
		pair.did(pair.bo, [{ command: "bring_back", what }]);
		expect(told(back())[0]).toEqual(["Brought back", "brought back"]);
	});

	it("says what was agreed on", () => {
		const set = change(JOY, [agree("r2", ["$Joy"])]);
		expect(told([set])).toEqual([["Consensus: new", "new"]]);
		expect(set.of.coders.name(set.by?.by ?? "")).toBe("Bo");
		const cleared = change([...JOY, agree("r2", ["$Joy"])], [agree("r2", null)]);
		expect(told([cleared])).toEqual([["Consensus: cleared", "cleared"]]);
		const other = change(JOY, [agree("r2", ["$Joy"])], [agree("r2", ["$Fear"])]);
		expect(reason(other)).toBe("The two copies agreed on something different.");
		expect(choices(other)).toEqual(["Keep yours", "Use Bo's"]);
	});
});

describe("units and what the columns are for", () => {
	it("says what became of units", () => {
		const what: Work = { kind: "units", units: ["r2"] };
		const out = change([], [{ command: "leave_out", what }]);
		expect(told([out])).toEqual([["Left out", "left out"]]);
		const back = change([{ command: "leave_out", what }], [{ command: "bring_back", what }]);
		expect(told([back])).toEqual([["Brought back", "brought back"]]);
	});

	it("says how many units of an import are new here", () => {
		// The same table gives the same units, and x,two is there under another id.
		const more = "who,text\nz,four\nx,two\n";
		const imports = (pair: Pair) => {
			const views = pair.changes().filter((c) => c.change.about === "batch");
			return views.map((v) => [happened(v, NOBODY), v.theirs && inWords(v.change, v.theirs)]);
		};
		expect(imports(new Pair().adds("bo", more))).toEqual([["2 units added", "2 units, all new"]]);
		expect(imports(new Pair().adds("bo", more).adds("ana", more))).toEqual([
			["2 units added, none of them new", "2 units, none of them new"],
		]);
	});

	it("says each part of the setup", () => {
		const pair = new Pair();
		const { setup } = pair.bo.query({ query: "project" });
		pair.did(pair.bo, [
			{
				command: "put_setup",
				setup: {
					...setup,
					group_by: ["who"],
					order: { kind: "sorted", keys: [{ field: "text", descending: true }] },
					show: [
						{ field: "text", renderer: "code", options: { language: "python" }, table: false },
						{ field: "who", renderer: "text", options: {}, table: true },
					],
					layout: "table",
					page_size: 20,
					filters: [{ kind: "field_is", field: "who", values: ["x"] }],
				},
			},
		]);
		const items = pair.news().filter((item) => item.about.about === "setup");
		const said = items.map((item) => {
			const { change, theirs } = item.changes[0] as ChangeView;
			return `${title(item)}: ${theirs && inWords(change, theirs)}`;
		});
		expect(said).toEqual([
			"Group by: who",
			"Order: text (descending)",
			"Shown: text (code, python; not in tables), who",
			"Layout: a table",
			"Units per page: 20",
			'Filters: units where: who is "x"',
		]);
	});
});

describe("what has to be decided", () => {
	const JOY = [code("Joy")];
	const name = (to: string): Command => ({ command: "edit_node", id: "$Joy", name: to });

	it("offers both names, or another one", () => {
		const view = change(JOY, [name("Bliss")], [name("Glee")]);
		expect(reason(view)).toBe("Both copies changed this, and neither knew of the other.");
		expect(choices(view)).toEqual(["Keep yours", "Use Bo's", "Write it"]);
		expect(whose({ ...view, by: null }, view.of.coders)).toBe("The file's");
	});

	it("says what a deletion did not know", () => {
		const remove = { command: "delete_node", id: "$Joy" } as const;
		const view = change(JOY, [remove], [name("Glee"), put("r2", ["$Joy"])]);
		expect(reason(view)).toBe(
			'Whoever deleted it did not know that your copy changed "Glee" and uses it in 1 coding.',
		);
		expect(choices(view)).toEqual(["Keep it", "Delete it"]);
		const mine = change(JOY, [name("Bliss")], [remove]);
		expect(reason(mine)).toBe('Your copy deleted it, but the file changed "Bliss".');
		expect(choices(mine)).toEqual(["Keep it deleted", "Restore it"]);
	});

	it("says what cannot both hold", () => {
		const into = (from: string, to: string): Command => ({ command: "merge_node", from, into: to });
		const view = change([...JOY, code("Fear")], [into("$Joy", "$Fear")], [into("$Fear", "$Joy")]);
		expect(reason(view)).toMatch(/^Your copy did something else with ".*", and the two cannot/);
	});

	it("asks whether a code made twice is the same", () => {
		const pair = new Pair([group("Feelings")]);
		pair.did(pair.ana, [code("Joy", "$Feelings", "Glad"), code("Calm", "$Feelings", "At ease")]);
		pair.did(pair.bo, [code("Joy"), code("Calm", "$Feelings", "Not upset")]);
		const items = pair.news().filter((item) => item.about.about === "new_node");
		expect(items.map(({ changes }) => changes.map(reason))).toEqual([
			["Both copies have it, but describe it differently."],
			["Your copy has one with this name in another place. Is it the same?"],
		]);
		expect(items.map(outcome)).toEqual(["open", "open"]);
	});
});

describe("what becomes of a thing", () => {
	const item = (...fates: string[]) =>
		({ changes: fates.map((fate) => ({ fate: { fate }, by: null })) }) as unknown as MergeItem;

	it("sums up its changes", () => {
		expect(outcome(item("take", "write"))).toBe("in");
		expect(outcome(item("leave"))).toBe("out");
		expect(outcome(item("take", "leave", "shown"))).toBe("some");
		expect(outcome(item("take", "open"))).toBe("open");
		expect(outcome(item("same"))).toBe("same");
		expect(outcome(item("shown"))).toBe("shown");
	});

	it("names everybody who made them once", () => {
		const by = (who: string | null) => ({ by: who && { by: who, t: 1 } });
		const all = { changes: [by("a"), by("b"), by("a"), by(null)] } as unknown as MergeItem;
		const coders = { me: "b", name: (id: string) => id.toUpperCase() };
		expect(makers(all, coders)).toBe("A, You");
	});

	it("lists names", () => {
		expect([listed([]), listed(["A"]), listed(["A", "B"]), listed(["A", "B", "C"])]).toEqual([
			"",
			"A",
			"A and B",
			"A, B and C",
		]);
	});
});
