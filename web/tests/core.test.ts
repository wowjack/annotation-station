import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import {
	CoreError,
	CoreFatalError,
	classify,
	coreVersion,
	diffLines,
	ImportJob,
	importers,
	Session,
	unpackBundle,
} from "$lib/core";
import { bytes, entropy, loadCore, text } from "./wasm";

beforeAll(loadCore);

const CSV = bytes("id,text\na,first answer\nb,second answer\n");

function newProject(): { project: Uint8Array; units: Uint8Array } {
	const job = new ImportJob();
	job.addFile("answers.csv", CSV, 1_700_000_000_000);
	const options = { id_columns: ["id"] };
	const files = job.createProject(
		"long-table",
		options,
		"Study",
		job.preview("long-table", options).default_setup,
		1_800_000_000_000,
		entropy(),
	);
	job.free();
	const find = (path: string) => {
		const file = files.find((f) => f.path === path);
		if (file === undefined) throw new Error(`no ${path}`);
		return file.bytes;
	};
	return { project: find("project.json"), units: find("data/units.json") };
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
		const { project, units } = newProject();
		expect(text(project)).toContain('"importer": "long-table"');
		const s = Session.open(project, units);
		expect(s.savePlan()).toEqual({ write: false, blocked: "no_identity" });
		const me = s.setIdentity({ kind: "new", name: "Alex" }, 1_800_000_000_100, entropy(2));
		expect(me).toMatch(/^alex-[0-9a-f]{4}$/);
		expect(s.ownFileName()).toBe(`${me}.json`);
		const created = s.execute(
			{ command: "create_node", kind: "code", name: "Joy" },
			1_800_000_000_200,
			entropy(3),
		);
		expect(created.created).toHaveLength(1);
		const codebook = s.query({ query: "codebook" });
		expect(codebook.tree.map((n) => n.name)).toEqual(["Joy"]);
		expect(s.savePlan().write).toBe(true);
		const report = s.putFile(`${me}.json`, s.ownFileBytes(), 1_800_000_000_300);
		expect(report.status).toBe("ok");
		expect(s.savePlan().write).toBe(false);
		const info = s.query({ query: "project" });
		expect(info.coders.map((c) => c.name)).toEqual(["Alex"]);
		s.free();
	});

	it("exports files, and unpacks the bundle it packs", () => {
		const { project, units } = newProject();
		const s = Session.open(project, units);
		const me = s.setIdentity({ kind: "new", name: "Alex" }, 1_800_000_000_100, entropy(2));
		const codes = s.export({ export: "codes" });
		expect(codes.name).toBe("codes.csv");
		expect(codes.mime).toBe("text/csv;charset=utf-8");
		expect([...codes.bytes.slice(0, 3)]).toEqual([0xef, 0xbb, 0xbf]);
		// Creating a workbook reads the clock of the platform, which must exist here.
		const workbook = () => s.export({ export: "workbook", created_ms: 1_800_000_000_000 }).bytes;
		expect(workbook()).toEqual(workbook());
		const bundle = s.export({ export: "bundle" });
		expect(bundle.name).toBe("study.zip");
		expect(unpackBundle(bundle.bytes)).toEqual([
			{ path: "project.json", bytes: project },
			{ path: "data/units.json", bytes: units },
			{ path: `coders/${me}.json`, bytes: s.ownFileBytes() },
		]);
		expect(() => unpackBundle(workbook())).toThrow(CoreError);
		s.free();
	});

	it("turns refusals into CoreError with their code", () => {
		const { project, units } = newProject();
		const s = Session.open(project, units);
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
		const badFile = refused(() => Session.open(bytes("{}"), units));
		expect((badFile as CoreError).code).toBe("invalid_file");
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
