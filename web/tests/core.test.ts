import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import {
	CoreError,
	CoreFatalError,
	classify,
	coreVersion,
	diffLines,
	diffWords,
	ImportJob,
	importers,
	type ProjectFile,
	packFiles,
	Session,
	unpackBundle,
} from "$lib/core";
import type { About } from "$lib/core/types/About";
import type { Decisions } from "$lib/core/types/Decisions";
import type { MergeFilter } from "$lib/core/types/MergeFilter";
import { bytes, entropy, loadCore, text } from "./wasm";

beforeAll(loadCore);

const CSV = bytes("id,text\na,first answer\nb,second answer\n");

const T = 1_800_000_000_000;

function newProject(): ProjectFile[] {
	const job = new ImportJob();
	job.addFile("answers.csv", CSV, 1_700_000_000_000);
	const options = { id_columns: ["id"] };
	const { default_setup } = job.preview("long-table", options);
	const files = job.createProject("long-table", options, "Study", default_setup, T, entropy());
	job.free();
	return files;
}

describe("the core through WASM", () => {
	it("reports the Cargo workspace version", () => {
		const cargo = readFileSync(new URL("../../Cargo.toml", import.meta.url), "utf8");
		const expected = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(cargo)?.[1];
		expect(coreVersion()).toBe(expected);
	});

	it("is the web app's version too (docs/VERSIONING.md)", () => {
		const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
		expect(pkg.version).toBe(coreVersion());
	});

	it("lists importers and previews an import", () => {
		expect(importers().map((i) => i.id)).toEqual(["long-table", "wide-table", "sheet-per-group"]);
		const job = new ImportJob();
		job.addFile("answers.csv", CSV, 1);
		expect(job.options("long-table", {}).map((o) => o.key)).toEqual(["header_row", "id_columns"]);
		const preview = job.preview("long-table", {});
		expect(preview.total).toBe(2);
		expect(preview.units[0]).toEqual({ id: "r2", values: ["a", "first answer"] });
	});

	it("creates, opens and works on a project", () => {
		const files = newProject();
		expect(files.map((f) => f.path)).toEqual([
			"project.json",
			expect.stringMatching(/^data\/d_[0-9a-z]{10}\.json$/),
		]);
		const s = Session.open(files, T);
		expect(() => s.ownFile()).toThrow("no identity");
		const me = s.setIdentity({ kind: "new", name: "Alex" }, T + 100, entropy(2));
		expect(me).toMatch(/^alex-[0-9a-f]{4}$/);
		expect(s.ownFile().path).toBe(`coders/${me}.json`);
		const created = s.execute(
			{ command: "create_node", kind: "code", name: "Joy" },
			T + 200,
			entropy(3),
		);
		expect(created.created).toHaveLength(1);
		expect(s.query({ query: "codebook" }).tree.map((n) => n.name)).toEqual(["Joy"]);
		expect(text(s.ownFile().bytes)).toContain('"Joy"');
		expect(s.files()).toEqual([...files, s.ownFile()]);
		const again = Session.open(s.files(), T);
		expect(again.query({ query: "project" }).coders.map((c) => c.name)).toEqual(["Alex"]);
		again.free();
		s.free();
	});

	it("exports files, and unpacks the bundle it packs", () => {
		const s = Session.open(newProject(), T);
		s.setIdentity({ kind: "new", name: "Alex" }, T + 100, entropy(2));
		const codes = s.export({ export: "codes" });
		expect(codes.name).toBe("codes.csv");
		expect(codes.mime).toBe("text/csv;charset=utf-8");
		expect([...codes.bytes.slice(0, 3)]).toEqual([0xef, 0xbb, 0xbf]);
		// Creating a workbook reads the clock of the platform, which must exist here.
		const workbook = () => s.export({ export: "workbook", created_ms: T }).bytes;
		expect(workbook()).toEqual(workbook());
		const bundle = s.export({ export: "bundle", exported_ms: T, date: "2026-12-28" });
		expect(bundle.name).toBe("study-alex-2026-12-28.zip");
		expect(unpackBundle(bundle.bytes)).toEqual(s.files());
		// Files that cannot be opened are packed as they are.
		const odd = [{ path: "project.json", bytes: bytes("{}") }];
		const packed = packFiles(odd);
		expect([...packed.slice(0, 2)]).toEqual([0x50, 0x4b]);
		expect(() => unpackBundle(packed)).toThrow("project.json: ");
		expect(() => unpackBundle(workbook())).toThrow(CoreError);
		s.free();
	});

	it("turns refusals into CoreError with their code", () => {
		const files = newProject();
		const s = Session.open(files, T);
		const refused = (fn: () => unknown) => {
			try {
				fn();
			} catch (e) {
				return e;
			}
			throw new Error("expected a refusal");
		};
		const noIdentity = refused(() => s.execute({ command: "set_name", name: "X" }, 1, entropy()));
		expect(noIdentity).toBeInstanceOf(CoreError);
		expect((noIdentity as CoreError).code).toBe("invalid_request");
		const badFile = refused(() =>
			Session.open([{ path: "project.json", bytes: bytes("{}") }, ...files.slice(1)], T),
		);
		expect((badFile as CoreError).code).toBe("invalid_file");
		expect((badFile as CoreError).detail.file).toBe("project.json");
		const badTime = refused(() => s.setIdentity({ kind: "new", name: "A" }, 1.5, entropy()));
		expect((badTime as CoreError).message).toContain("not a time");
		const badEntropy = refused(() =>
			s.setIdentity({ kind: "new", name: "A" }, 1, new Uint8Array(3)),
		);
		expect((badEntropy as CoreError).message).toContain("16 bytes");
		// Requests the types forbid still get a clean refusal, not a trap.
		const malformed = refused(() => s.query(JSON.parse('{"query": "nope"}')));
		expect((malformed as CoreError).code).toBe("invalid_request");
		expect(s.revision()).toBeGreaterThanOrEqual(0);
	});
});

describe("merging a file", () => {
	/** My project with a code, and a file of a copy in which Bo renamed it and coded a unit. */
	function copies() {
		const mine = Session.open(newProject(), T);
		const me = mine.setIdentity({ kind: "new", name: "Ana" }, T + 1, entropy(2));
		const made = mine.execute(
			{ command: "create_node", kind: "code", name: "Joy" },
			T + 2,
			entropy(3),
		);
		const joy = made.created[0] ?? "";
		const theirs = Session.open(mine.files(), T + 3);
		const bo = theirs.setIdentity({ kind: "new", name: "Bo" }, T + 3, entropy(4));
		theirs.execute({ command: "edit_node", id: joy, name: "Delight" }, T + 4, entropy(5));
		theirs.execute(
			{ command: "set_codes", units: ["a"], add: [joy], remove: [] },
			T + 5,
			entropy(6),
		);
		const zip = theirs.export({ export: "bundle", exported_ms: T + 6, date: "2027-01-15" }).bytes;
		theirs.free();
		return { mine, me, joy, bo, zip };
	}
	const nothing: Decisions = { acts: [], notes: [] };
	const everything: MergeFilter = { show: "everything", section: null, by: null };
	const names = (session: Session) =>
		session.query({ query: "codebook" }).tree.map((node) => node.name);

	it("compares, decides and takes in without touching the session", () => {
		const { mine, joy, bo, zip } = copies();
		const incoming = mine.incoming(zip, nothing);
		const { by, all, unlike_mine } = incoming.overview(T + 10);
		expect([by, unlike_mine]).toEqual([bo, 0]);
		expect(all).toEqual({ changes: 3, ask: 0, open: 0, left_out: 0 });

		const renamed: About = { about: "node", codebook: "b_0000000000", node: joy, part: "name" };
		const { items, total } = incoming.list(everything, 0);
		expect(total).toBe(3);
		const listed = items.flatMap((item) => item.changes.map((c) => c.change));
		expect(listed).toContainEqual(renamed);
		const detail = incoming.detail(renamed);
		expect(detail?.item.changes[0]).toMatchObject({
			mine: { value: "text", text: "Joy" },
			theirs: { value: "text", text: "Delight" },
			fate: { fate: "take" },
		});
		expect(incoming.detail({ ...renamed, part: "color" })).not.toBeNull();
		expect(
			incoming.detail({
				about: "node",
				codebook: "b_0000000000",
				node: "c_0000000000",
				part: "name",
			}),
		).toBeNull();

		incoming.decide([{ which: "one", change: renamed }], { choice: "leave" });
		incoming.note({ kind: "node", node: joy }, "Joy is shorter.");
		const decisions = incoming.decisions();
		const { files, coded } = incoming.accept(T + 20, entropy(7));
		incoming.free();
		expect(coded).toEqual(["a"]);
		expect(names(mine)).toEqual(["Joy"]);

		const after = Session.open(files, T + 30);
		expect(names(after)).toEqual(["Joy"]);
		expect(after.query({ query: "project" }).coders.map((c) => c.name)).toEqual(["Ana", "Bo"]);
		after.free();

		// The same decisions lead to the same again; without them, the name comes in.
		const again = mine.incoming(zip, decisions);
		expect(again.overview(T + 10).all.left_out).toBe(1);
		again.decide([{ which: "one", change: renamed }], null);
		expect(again.overview(T + 10).all.left_out).toBe(0);
		const taken = Session.open(again.accept(T + 20, entropy(7)).files, T + 30);
		expect(names(taken)).toEqual(["Delight"]);
		again.free();
		taken.free();
		mine.free();
	});

	it("says no with a CoreError", () => {
		const { mine, joy, zip } = copies();
		expect(() => mine.incoming(bytes("PK"), nothing)).toThrow(CoreError);
		expect(() => mine.incoming(zip, {} as Decisions)).toThrow(CoreError);
		// Both renamed it: that has to be decided first.
		mine.execute({ command: "edit_node", id: joy, name: "Gladness" }, T + 7, entropy(8));
		const incoming = mine.incoming(zip, nothing);
		expect(incoming.overview(T + 10).all.open).toBe(1);
		expect(() => incoming.accept(T + 20, entropy(7))).toThrow(CoreError);
		incoming.free();
		mine.free();
	});
});

describe("diffLines", () => {
	it("diffs through WASM without reading a clock", () => {
		// Instant::now() traps on wasm32; a diff must not need it.
		expect(diffLines("a\r\nb\nc\n", "a\nc\nd")).toEqual([
			{ tag: "equal", old_line: 1, new_line: 1, text: "a" },
			{ tag: "delete", old_line: 2, new_line: null, text: "b" },
			{ tag: "equal", old_line: 3, new_line: 2, text: "c" },
			{ tag: "insert", old_line: null, new_line: 3, text: "d" },
		]);
	});

	it("marks the words that differ on both sides", () => {
		expect(diffWords("a code", "a good code")).toEqual({
			old: [{ text: "a code", differs: false }],
			new: [
				{ text: "a ", differs: false },
				{ text: "good ", differs: true },
				{ text: "code", differs: false },
			],
		});
	});

	it("refuses texts over its limits with limit_exceeded", () => {
		try {
			diffLines("x\n".repeat(50_001), "");
			throw new Error("expected a refusal");
		} catch (e) {
			expect(e).toBeInstanceOf(CoreError);
			expect((e as CoreError).code).toBe("limit_exceeded");
		}
	});
});

describe("classify", () => {
	it("recognizes errors the core returned and treats anything else as fatal", () => {
		const returned = classify(
			new Error('{"code":"not_live","message":"gone","detail":{"node":"c_1"}}'),
		);
		expect(returned).toBeInstanceOf(CoreError);
		expect((returned as CoreError).detail).toEqual({ node: "c_1" });
		expect(classify(new WebAssembly.RuntimeError("unreachable"))).toBeInstanceOf(CoreFatalError);
		expect(classify(new Error("{not json"))).toBeInstanceOf(CoreFatalError);
		expect(classify(new Error('{"code":1}'))).toBeInstanceOf(CoreFatalError);
		expect(classify("a string")).toBeInstanceOf(CoreFatalError);
	});
});
