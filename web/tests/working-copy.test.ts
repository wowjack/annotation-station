import { readdirSync, readFileSync } from "node:fs";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { ImportJob, type ProjectFile, Session } from "$lib/core";
import { mustTell, told } from "$lib/session/conversion";
import { isDownloaded, recordDownloaded, undownloadedCoders } from "$lib/session/downloads";
import { joinProject, rememberedIdentity, rememberIdentity } from "$lib/session/identity";
import {
	filesOfBundle,
	filesOfFolder,
	importProject,
	removeProject,
} from "$lib/session/working-copy";
import { keepOriginals, listBackups } from "$lib/storage/backups";
import { mayDeleteStoredData } from "$lib/storage/capabilities";
import { listWorkingCopies, workingCopy } from "$lib/storage/working-copies";
import { FakeDir } from "./fake-fs";
import { bytes, entropy, loadCore, text } from "./wasm";

const T = 1_800_000_000_000;
let opfs: FakeDir;

/** Web Locks as far as the app uses them: shared or exclusive, if available. */
function fakeLocks() {
	const held = new Map<string, { shared: boolean; count: number }>();
	return {
		async request(
			name: string,
			options: LockOptions,
			run: (lock: { name: string } | null) => Promise<void> | undefined,
		) {
			const shared = options.mode === "shared";
			const now = held.get(name);
			if (now && !(shared && now.shared)) {
				if (!options.ifAvailable) throw new Error("the fake cannot wait");
				return run(null);
			}
			held.set(name, { shared, count: (now?.count ?? 0) + 1 });
			try {
				await run({ name });
			} finally {
				const left = (held.get(name)?.count ?? 1) - 1;
				if (left === 0) held.delete(name);
				else held.set(name, { shared, count: left });
			}
		},
	};
}

/** `localStorage`: entries are the object's own properties, methods are not. */
function fakeLocalStorage(): Storage {
	return Object.create({
		getItem(this: Record<string, string>, key: string) {
			return this[key] ?? null;
		},
		setItem(this: Record<string, string>, key: string, value: string) {
			this[key] = value;
		},
		removeItem(this: Record<string, string>, key: string) {
			delete this[key];
		},
	}) as Storage;
}

beforeAll(loadCore);
beforeEach(() => {
	opfs = new FakeDir();
	vi.stubGlobal("navigator", {
		storage: { getDirectory: async () => opfs.asHandle(), persist: async () => true },
		locks: fakeLocks(),
	});
	vi.stubGlobal("localStorage", fakeLocalStorage());
});
afterEach(() => vi.unstubAllGlobals());

/** A new project's two files. */
function newProject(csv = "text\none\ntwo\n"): ProjectFile[] {
	const job = new ImportJob();
	job.addFile("a.csv", bytes(csv), 1);
	const setup = job.preview("long-table", {}).default_setup;
	const files = job.createProject("long-table", {}, "Study", setup, T, entropy(9));
	job.free();
	return files;
}

const open = (files: ProjectFile[]): Session => {
	const get = (path: string) => files.find((f) => f.path === path)?.bytes ?? new Uint8Array();
	return Session.open(get("project.json"), get("data/units.json"));
};

/** A coder who adds codes one after another; gives their file after each. */
function coderFiles(files: ProjectFile[], name: string, seed: number, codes: string[]) {
	const s = open(files);
	const id = s.setIdentity({ kind: "new", name }, T, entropy(seed));
	const versions = codes.map((code, i) => {
		s.execute(
			{ command: "create_node", kind: "code", name: code },
			T + (i + 1) * 1000,
			entropy(seed + i + 1),
		);
		return { path: `coders/${id}.json`, bytes: s.ownFileBytes() };
	});
	s.free();
	return { id, path: `coders/${id}.json`, versions };
}

/** The content of a file in the working copy of the only project. */
async function stored(projectId: string, path: string): Promise<string> {
	return text((await (await workingCopy(projectId, false))?.read(path)) ?? new Uint8Array());
}

async function importAndClose(files: ProjectFile[]) {
	const { session, ...rest } = await importProject(files);
	session.free();
	return rest;
}

describe("importing into a working copy", () => {
	it("copies the project byte for byte and opens it", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const given = [...files, ...alex.versions];
		const { projectId, name, skipped } = await importAndClose(given);
		expect(name).toBe("Study");
		expect(skipped).toEqual([]);
		for (const f of given) expect(await stored(projectId, f.path)).toBe(text(f.bytes));
		expect((await listWorkingCopies()).map((c) => [c.projectId, c.name])).toEqual([
			[projectId, "Study"],
		]);
	});

	it("loses nothing when an older copy of the folder is imported", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope", "Fear"]);
		const bo = coderFiles(files, "Bo", 40, ["Calm"]);
		const [older, newer] = alex.versions as [ProjectFile, ProjectFile];
		const { projectId } = await importAndClose([...files, newer, ...bo.versions]);
		// Without Bo's file, and with Alex's before "Fear".
		await importAndClose([...files, older]);
		expect(await stored(projectId, alex.path)).toBe(text(newer.bytes));
		expect(await stored(projectId, bo.path)).toBe(text(bo.versions[0]?.bytes as Uint8Array));
	});

	it("joins work that went separate ways", async () => {
		const files = newProject();
		const s = open(files);
		const id = s.setIdentity({ kind: "new", name: "Alex" }, T, entropy(20));
		const base = s.ownFileBytes();
		s.free();
		const path = `coders/${id}.json`;
		const branch = (code: string, seed: number) => {
			const b = open(files);
			b.putFile(`${id}.json`, base, T);
			b.setIdentity({ kind: "existing", coder: id }, T, entropy(seed));
			b.execute(
				{ command: "create_node", kind: "code", name: code },
				T + seed * 1000,
				entropy(seed),
			);
			const out = { path, bytes: b.ownFileBytes() };
			b.free();
			return out;
		};
		const { projectId } = await importAndClose([...files, branch("Laptop", 60)]);
		await importAndClose([...files, branch("Desktop", 61)]);
		const joined = await stored(projectId, path);
		expect(joined).toContain("Laptop");
		expect(joined).toContain("Desktop");
		// The joined file exists nowhere else yet.
		const copy = await workingCopy(projectId, true);
		expect(await undownloadedCoders(projectId, copy)).toEqual([id]);
	});

	it("leaves out damaged coder files, says so, and keeps its own good copy", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const { projectId } = await importAndClose([...files, ...alex.versions]);
		const again = await importAndClose([...files, { path: alex.path, bytes: bytes("{ damaged") }]);
		expect(again.skipped?.map((s) => s.name)).toEqual([alex.path]);
		expect(await stored(projectId, alex.path)).toBe(text(alex.versions[0]?.bytes as Uint8Array));
	});

	it("never replaces a file of the working copy that cannot be read", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const { projectId } = await importAndClose([...files, ...alex.versions]);
		await (await workingCopy(projectId, true)).write(alex.path, bytes("{ damaged"));
		await expect(importProject([...files, ...alex.versions])).rejects.toThrow("cannot be read");
		expect(await stored(projectId, alex.path)).toBe("{ damaged");
	});

	const changed = (files: ProjectFile[], path: string, from: string, to: string) =>
		files.map((f) =>
			f.path === path ? { path, bytes: bytes(text(f.bytes).replace(from, to)) } : f,
		);

	it("refuses a project whose units changed, and changes nothing", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const { projectId } = await importAndClose(files);
		const other = changed(files, "data/units.json", '"one"', '"uno"');
		await expect(importProject([...other, ...alex.versions])).rejects.toThrow("data/units.json");
		expect(await (await workingCopy(projectId, true)).list("coders")).toEqual([]);
		expect(await stored(projectId, "data/units.json")).toContain('"one"');
	});

	it("takes over what the folder says about the project, and keeps the work", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		// As made before projects said what their columns are for.
		const setup = text(files.find((f) => f.path === "project.json")?.bytes as Uint8Array);
		const old = files.map((f) =>
			f.path === "project.json"
				? {
						...f,
						bytes: bytes(
							`${setup.slice(0, setup.indexOf(',\n  "setup"'))}\n}\n`.replace(
								'"version": "2.0"',
								'"version": 1',
							),
						),
					}
				: f,
		);
		const { projectId } = await importAndClose([...old, ...alex.versions]);
		expect(await stored(projectId, "project.json")).not.toContain('"setup"');
		const described = changed(files, "project.json", '"layout": "focus"', '"layout": "list"');
		await importAndClose(described);
		expect(await stored(projectId, "project.json")).toContain('"layout": "list"');
		expect(await stored(projectId, alex.path)).toContain("Hope");
		// An old bundle does not take it away again.
		await importAndClose(old);
		expect(await stored(projectId, "project.json")).toContain('"layout": "list"');
	});

	it("refuses what is not a project", async () => {
		await expect(importProject([])).rejects.toThrow("not an Annotation Station project");
		expect(await listWorkingCopies()).toEqual([]);
	});

	it("completes a first import that was interrupted", async () => {
		const files = newProject();
		const { projectId } = await importAndClose(files);
		const dir = await (await opfs.getDirectoryHandle("projects")).getDirectoryHandle(projectId);
		dir.remove("project.json");
		dir.put("data/units.json", "half");
		expect((await listWorkingCopies())[0]?.name).toBeNull();
		await importAndClose(files);
		for (const f of files) expect(await stored(projectId, f.path)).toBe(text(f.bytes));
	});

	it("waits its turn: not while a session has the project open", async () => {
		const files = newProject();
		const { projectId } = await importAndClose(files);
		const leave = await joinProject(projectId);
		await expect(importProject(files)).rejects.toThrow("another tab");
		await expect(removeProject(projectId)).rejects.toThrow("another tab");
		expect(await listWorkingCopies()).toHaveLength(1);
		leave?.();
		await new Promise((r) => setTimeout(r));
		await importAndClose(files);
	});
});

/** A project frozen as an earlier version wrote it (crates/core/tests/fixtures/compat). */
function frozen(version: string): ProjectFile[] {
	const dir = new URL(
		`../../crates/core/tests/fixtures/compat/${version}/project/`,
		import.meta.url,
	);
	const read = (path: string) => ({
		path,
		bytes: new Uint8Array(readFileSync(new URL(path, dir))),
	});
	const coders = readdirSync(new URL("coders/", dir)).sort();
	return [read("project.json"), read("data/units.json"), ...coders.map((c) => read(`coders/${c}`))];
}

describe("a project from an earlier major version", () => {
	it("keeps the files as they were before converting them, and says so once", async () => {
		const files = frozen("1.x");
		const { projectId, conversion } = await importAndClose(files);
		expect(conversion?.report.converts).toBe(true);
		expect(conversion?.report.oldest).toBe("1.x");
		expect(conversion?.kept).toBe(true);
		const [backup, ...others] = await listBackups(projectId);
		expect(others).toEqual([]);
		expect(backup?.version).toBe("1.x");
		const kept = (await backup?.files()) ?? [];
		expect(kept.map((f) => [f.path, text(f.bytes)])).toEqual(
			files.map((f) => [f.path, text(f.bytes)]),
		);
		// The copy's coder files are converted; what it was is in the backup.
		expect(await stored(projectId, "coders/alex-7f3a.json")).toContain('"version": "2.0"');

		expect(mustTell(projectId, conversion)).toBe(true);
		told(projectId, conversion as NonNullable<typeof conversion>);
		expect(mustTell(projectId, conversion)).toBe(false);

		// Bringing in the same files again adds nothing to what is kept, nor the converted ones.
		await importAndClose(files);
		await importAndClose([
			...files.slice(0, 2),
			{
				path: "coders/alex-7f3a.json",
				bytes: bytes(await stored(projectId, "coders/alex-7f3a.json")),
			},
		]);
		expect(((await (await listBackups(projectId))[0]?.files()) ?? []).length).toBe(files.length);

		await removeProject(projectId);
		expect(await listBackups(projectId)).toEqual([]);
		expect(Object.keys(localStorage)).toEqual([]);
	});

	it("keeps a differing copy of a coder file beside the first", async () => {
		const files = frozen("1.x").slice(0, 3);
		const alex = files[2] as ProjectFile;
		await keepOriginals("p", "1.x", files);
		const changed = { ...alex, bytes: bytes(`${text(alex.bytes)} `) };
		await keepOriginals("p", "1.x", [...files, changed]);
		const kept = (await (await listBackups("p"))[0]?.files()) ?? [];
		expect(kept.map((f) => f.path)).toEqual([
			"project.json",
			"data/units.json",
			"coders/alex-7f3a (2).json",
			"coders/alex-7f3a.json",
		]);
	});

	it("is nothing to tell for a project of this version", async () => {
		const { conversion, projectId } = await importAndClose(frozen("2.0"));
		expect(conversion).toBeNull();
		expect(await listBackups(projectId)).toEqual([]);
	});
});

describe("reading what the user chose", () => {
	const chosen = (path: string, content: Uint8Array | string) => {
		const file = new File([content as BlobPart], path.split("/").pop() as string);
		Object.defineProperty(file, "webkitRelativePath", { value: path });
		return file;
	};

	it("takes only project files from a folder", async () => {
		const files = await filesOfFolder([
			chosen("study/project.json", "p"),
			chosen("study/data/units.json", "u"),
			chosen("study/data/source.csv", "x"),
			chosen("study/coders/alex-1.json", "a"),
			chosen("study/coders/.alex-1.json.swp", "x"),
			chosen("study/coders/~lock.json", "x"),
			chosen("study/coders/old/alex-1.json", "x"),
			chosen("study/backup/project.json", "x"),
		]);
		expect(files.map((f) => [f.path, text(f.bytes)])).toEqual([
			["project.json", "p"],
			["data/units.json", "u"],
			["coders/alex-1.json", "a"],
		]);
	});

	it("reads a bundle the app made", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const s = open(files);
		s.putFile(`${alex.id}.json`, alex.versions[0]?.bytes as Uint8Array, T);
		const bundle = s.export({ export: "bundle" });
		s.free();
		const read = await filesOfBundle(new File([bundle.bytes as BlobPart], bundle.name));
		expect(read.map((f) => [f.path, text(f.bytes)])).toEqual(
			[...files, ...alex.versions]
				.sort((a, b) => order(a.path) - order(b.path))
				.map((f) => [f.path, text(f.bytes)]),
		);
	});

	const order = (path: string) =>
		path === "project.json" ? 0 : path === "data/units.json" ? 1 : 2;
});

describe("what was downloaded", () => {
	it("is known by digest, per project and coder", async () => {
		expect(await isDownloaded("p", "alex", bytes("1"))).toBe(false);
		await recordDownloaded("p", "alex", bytes("1"));
		expect(await isDownloaded("p", "alex", bytes("1"))).toBe(true);
		expect(await isDownloaded("p", "alex", bytes("2"))).toBe(false);
		expect(await isDownloaded("p", "bo", bytes("1"))).toBe(false);
		expect(await isDownloaded("q", "alex", bytes("1"))).toBe(false);
		// The digest only, never the content.
		expect(Object.values(localStorage)).toEqual([expect.stringMatching(/^[0-9a-f]{64}$/)]);
	});

	it("includes what an import found in the folder", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope", "Fear"]);
		const [older, newer] = alex.versions as [ProjectFile, ProjectFile];
		const { projectId } = await importAndClose([...files, older]);
		const copy = await workingCopy(projectId, true);
		expect(await undownloadedCoders(projectId, copy)).toEqual([]);
		await copy.write(alex.path, newer.bytes);
		expect(await undownloadedCoders(projectId, copy)).toEqual([alex.id]);
		// Importing the older file again does not make the newer work safe.
		await importAndClose([...files, older]);
		expect(await undownloadedCoders(projectId, copy)).toEqual([alex.id]);
	});
});

describe("removing a project from this browser", () => {
	it("deletes its copy and what is remembered of it, and nothing else", async () => {
		const files = newProject();
		const alex = coderFiles(files, "Alex", 20, ["Hope"]);
		const { projectId } = await importAndClose([...files, ...alex.versions]);
		rememberIdentity(projectId, alex.id);
		rememberIdentity("other", "bo");
		(await opfs.getDirectoryHandle("projects")).put("other/project.json", '{"name":"Other"}');
		await removeProject(projectId);
		expect((await listWorkingCopies()).map((c) => c.name)).toEqual(["Other"]);
		expect(Object.keys(localStorage)).toEqual(["annotation-station/identity/other"]);
		expect(rememberedIdentity("other")).toBe("bo");
	});
});

describe("mayDeleteStoredData", () => {
	it("is true for Safari's engine only", () => {
		const webkit = "Mozilla/5.0 (X) AppleWebKit/605.1.15 (KHTML, like Gecko)";
		expect(mayDeleteStoredData(`${webkit} Version/26.4 Safari/605.1.15`)).toBe(true);
		expect(mayDeleteStoredData(`${webkit} CriOS/147.0 Mobile/15E148 Safari/604.1`)).toBe(true);
		expect(
			mayDeleteStoredData("Mozilla/5.0 (X) AppleWebKit/537.36 Chrome/147.0 Safari/537.36"),
		).toBe(false);
		expect(mayDeleteStoredData("Mozilla/5.0 (X; rv:148.0) Gecko/20100101 Firefox/148.0")).toBe(
			false,
		);
	});
});
