import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { ImportJob, type ProjectFile, Session, unpackBundle } from "$lib/core";
import { recordDownloaded, undownloadedCoders, wholeProject } from "$lib/session/downloads";
import { rememberedCopy, rememberedIdentity, rememberIdentity } from "$lib/session/identity";
import {
	addProject,
	describeProject,
	importProject,
	openProject,
	removeProject,
} from "$lib/session/projects";
import { mayDeleteStoredData } from "$lib/storage/capabilities";
import { listWorkingCopies, workingCopy } from "$lib/storage/working-copies";
import { FakeDir } from "./fake-fs";
import { bytes, entropy, loadCore, text } from "./wasm";

const T = 1_800_000_000_000;
let opfs: FakeDir;

/** Web Locks as far as the app uses them: exclusive, if available. */
function fakeLocks() {
	const held = new Set<string>();
	return {
		async request(
			name: string,
			_options: LockOptions,
			run: (lock: { name: string } | null) => Promise<void> | undefined,
		) {
			if (held.has(name)) return run(null);
			held.add(name);
			try {
				await run({ name });
			} finally {
				held.delete(name);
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

/** A new project's files. */
function newProject(csv = "text\none\ntwo\n"): ProjectFile[] {
	const job = new ImportJob();
	job.addFile("a.csv", bytes(csv), 1);
	const setup = job.preview("long-table", {}).default_setup;
	const files = job.createProject("long-table", {}, "Study", setup, T, entropy(9));
	job.free();
	return files;
}

/** The project after someone joined it and added a code, their id, and it as a `.zip`. */
function withCoder(files: ProjectFile[], name: string, seed: number) {
	const s = Session.open(files, T);
	const id = s.setIdentity({ kind: "new", name }, T, entropy(seed));
	s.execute({ command: "create_node", kind: "code", name: "Hope" }, T + 1, entropy(seed + 1));
	const { name: zipName, bytes: zip } = s.export(wholeProject());
	const result = { id, files: s.files(), zip: new File([zip as BlobPart], zipName) };
	s.free();
	return result;
}

const show = (files: ProjectFile[]) => files.map((f) => [f.path, text(f.bytes)]);
const stored = async (projectId: string) => show(await (await workingCopy(projectId)).files());

/** Adds the project and lets go of it. Returns its id. */
async function add(files: ProjectFile[]): Promise<string> {
	const project = await addProject(files);
	await project.close();
	return project.projectId;
}

/** The directory of a project in the fake browser. */
async function directory(projectId: string): Promise<FakeDir> {
	return (await opfs.getDirectoryHandle("projects")).getDirectoryHandle(projectId);
}

describe("adding a project", () => {
	it("keeps its files byte for byte and opens it", async () => {
		const { files } = withCoder(newProject(), "Alex", 20);
		const project = await addProject(files);
		expect(project.name).toBe("Study");
		expect(show(project.session.files())).toEqual(show(files));
		expect(await stored(project.projectId)).toEqual(show(files));
		expect((await listWorkingCopies()).map((c) => [c.projectId, c.name])).toEqual([
			[project.projectId, "Study"],
		]);
		await project.close();
	});

	it("never replaces one that is there", async () => {
		const files = newProject();
		const projectId = await add(files);
		const { zip } = withCoder(files, "Alex", 20);
		await expect(importProject(zip)).rejects.toThrow("already in this browser");
		expect(await stored(projectId)).toEqual(show(files));
	});

	it("refuses a project with a damaged file, of another version, or nothing", async () => {
		const files = newProject();
		const changed = (path: string, from: RegExp, to: string) =>
			files.map((f) =>
				f.path === path ? { path, bytes: bytes(text(f.bytes).replace(from, to)) } : f,
			);
		const version = /"version": "[\d.]+"/;
		const data = files[1]?.path ?? "";
		for (const [given, why] of [
			[changed(data, /\{/, "["), `${data}: `],
			[changed("project.json", version, '"version": 4'), "saved by Annotation Station 1.x"],
			[changed("project.json", version, '"version": "99.0"'), "newer than this one"],
			[[], "no project.json"],
		] as const) {
			await expect(addProject([...given])).rejects.toThrow(why);
		}
		expect(await listWorkingCopies()).toEqual([]);
	});

	it("leaves nothing behind when it cannot be stored", async () => {
		const files = newProject();
		const projectId = await add(files);
		await removeProject(projectId);
		const full = new DOMException("The quota has been exceeded.", "QuotaExceededError");
		const createWritable = vi
			.spyOn(Object.getPrototypeOf(opfs.put("x", "")), "createWritable")
			.mockRejectedValue(full);
		await expect(addProject(files)).rejects.toThrow("quota");
		createWritable.mockRestore();
		expect(await listWorkingCopies()).toEqual([]);
		await add(files);
	});

	it("starts over where adding it was interrupted", async () => {
		const { files } = withCoder(newProject(), "Alex", 20);
		const projectId = await add(files);
		const dir = await directory(projectId);
		dir.remove("project.json");
		dir.put("coders/gone-0001.json", "from a project that was never complete");
		expect((await listWorkingCopies())[0]?.name).toBeNull();
		await add(files);
		expect(await stored(projectId)).toEqual(show(files));
	});
});

describe("opening a project", () => {
	it("is for one tab at a time", async () => {
		const files = newProject();
		const projectId = await add(files);
		const project = await openProject(projectId);
		await expect(openProject(projectId)).rejects.toThrow("another tab");
		await expect(removeProject(projectId)).rejects.toThrow("another tab");
		await expect(addProject(files)).rejects.toThrow("another tab");
		// Closing twice is closing once.
		await Promise.all([project.close(), project.close()]);
		await (await openProject(projectId)).close();
	});

	it("lets go of one that cannot be read", async () => {
		const files = newProject();
		const projectId = await add(files);
		const { path, bytes: good } = files[1] ?? { path: "", bytes: new Uint8Array() };
		const damaged = (await directory(projectId)).put(path, "{ half");
		await expect(openProject(projectId)).rejects.toThrow(`${path}: not valid JSON`);
		damaged.content = good;
		await (await openProject(projectId)).close();
	});

	it("says so if it was removed meanwhile", async () => {
		const projectId = await add(newProject());
		await removeProject(projectId);
		await expect(openProject(projectId)).rejects.toThrow("no longer in this browser");
		expect(await listWorkingCopies()).toEqual([]);
	});

	it("is not needed to see how far it is", async () => {
		const { files } = withCoder(newProject(), "Alex", 20);
		const projectId = await add(files);
		const details = await describeProject(await workingCopy(projectId));
		expect(details).toMatchObject({ units: 2, coded: 0, codes: 1, created: T });
		expect(details.coders.map((c) => [c.name, c.coded])).toEqual([["Alex", 0]]);
		expect(details.changed).toBeGreaterThan(0);
	});
});

describe("what was downloaded", () => {
	it("is known by digest, per project and coder", async () => {
		const file = (coder: string, content: string) => [
			{ path: `coders/${coder}.json`, bytes: bytes(content) },
		];
		expect(await undownloadedCoders("p", file("alex", "1"))).toEqual(["alex"]);
		await recordDownloaded("p", [
			...file("alex", "1"),
			{ path: "project.json", bytes: bytes("p") },
		]);
		expect(await undownloadedCoders("p", file("alex", "1"))).toEqual([]);
		expect(await undownloadedCoders("p", file("alex", "2"))).toEqual(["alex"]);
		expect(await undownloadedCoders("p", file("bo", "1"))).toEqual(["bo"]);
		expect(await undownloadedCoders("q", file("alex", "1"))).toEqual(["alex"]);
		// The digest only, never the content.
		expect(Object.values(localStorage)).toEqual([expect.stringMatching(/^[0-9a-f]{64}$/)]);
	});

	it("includes what came in a file, but not what was made here", async () => {
		const { id, files, zip } = withCoder(newProject(), "Alex", 20);
		const project = await importProject(zip);
		await project.close();
		expect(await undownloadedCoders(project.projectId, files)).toEqual([]);
		await removeProject(project.projectId);
		expect(await undownloadedCoders(await add(files), files)).toEqual([id]);
	});
});

describe("a project file", () => {
	it("is read whole", async () => {
		const { files, zip } = withCoder(newProject(), "Alex", 20);
		const read = unpackBundle(new Uint8Array(await zip.arrayBuffer()));
		expect(show(read)).toEqual(show(files));
	});

	it("is not read if it is far too large", async () => {
		const huge = new File([], "huge.zip");
		Object.defineProperty(huge, "size", { value: 501 * 1024 * 1024 });
		await expect(importProject(huge)).rejects.toThrow("larger than 500 MB");
	});
});

describe("removing a project from this browser", () => {
	it("deletes all that is kept and remembered of it, and nothing else", async () => {
		const { id, files } = withCoder(newProject(), "Alex", 20);
		const projectId = await add(files);
		opfs.put(`backups/${projectId}/1.0/project.json`, "{}");
		opfs.put("projects/other/project.json", '{"name":"Other"}');
		opfs.put("backups/other/1.0/project.json", "{}");
		expect(
			(await listWorkingCopies()).map((c) => [c.name, c.originals.map((o) => o.version)]),
		).toEqual([
			["Other", ["1.0"]],
			["Study", ["1.0"]],
		]);
		rememberIdentity(projectId, id, 0);
		rememberIdentity("other", "bo", 0);
		await removeProject(projectId);
		expect((await listWorkingCopies()).map((c) => c.name)).toEqual(["Other"]);
		expect([...(await opfs.getDirectoryHandle("backups")).children.keys()]).toEqual(["other"]);
		expect(Object.keys(localStorage)).toEqual([
			"annotation-station/identity/other",
			"annotation-station/copy/other/bo",
		]);
		expect(rememberedIdentity("other")).toBe("bo");
	});
});

describe("which of a coder's copies this is", () => {
	it("is remembered, and gets a new number where it is not", () => {
		const { id: coder, files } = withCoder(newProject(), "Alex", 20);
		const projectId = "p_0000000000";
		const open = (seed: number) => {
			const session = Session.open(files, T);
			const copy = rememberedCopy(projectId, coder);
			session.setIdentity({ kind: "existing", coder, copy }, T, entropy(seed));
			const number = session.copyNumber();
			session.free();
			return number;
		};
		const there = open(30);
		expect(there).toBeGreaterThan(99_999_999);
		expect(open(31)).not.toBe(there);
		rememberIdentity(projectId, coder, there);
		expect(open(32)).toBe(there);
		rememberIdentity(projectId, coder, 0);
		expect(open(33)).toBe(0);
		for (const damaged of ["", "7", "-1", "1e8", "0123456789", "NaN"]) {
			localStorage.setItem(`annotation-station/copy/${projectId}/${coder}`, damaged);
			expect(open(34)).toBeGreaterThan(99_999_999);
		}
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
