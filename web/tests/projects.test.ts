import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { type ProjectFile, Session, unpackBundle } from "$lib/core";
import * as pkg from "$lib/core/pkg/annotation_station_wasm.js";
import { recordDownloaded, undownloadedCoders } from "$lib/session/downloads";
import {
	forgetCopies,
	rememberedCopy,
	rememberedIdentity,
	rememberIdentity,
} from "$lib/session/identity";
import {
	addProject,
	describeProject,
	downloadProject,
	importProject,
	openProject,
	removeProject,
	undownloadedIn,
} from "$lib/session/projects";
import { mayDeleteStoredData } from "$lib/storage/capabilities";
import { listWorkingCopies, type WorkingCopy, workingCopy } from "$lib/storage/working-copies";
import { newBrowser, newProject, refuseLocalStorage, saved, show, T, withCoder } from "./browser";
import type { FakeDir } from "./fake-fs";
import { bytes, entropy, loadCore, text } from "./wasm";

let opfs: FakeDir;

beforeAll(loadCore);
beforeEach(() => {
	opfs = newBrowser();
});
afterEach(() => vi.unstubAllGlobals());

const stored = async (projectId: string) => show(await (await workingCopy(projectId)).files());

/** Adds the project and lets go of it. Returns its id. */
async function add(files: ProjectFile[]): Promise<string> {
	const project = await addProject(files);
	await project.close();
	return project.projectId;
}

/** The only project that is kept. */
async function kept(): Promise<WorkingCopy> {
	const [copy, ...others] = await listWorkingCopies();
	if (copy === undefined || others.length > 0) throw new Error("not exactly one project");
	return copy;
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
		const { files: theirs, zip } = withCoder(files, "Alex", 20);
		await expect(addProject(theirs)).rejects.toThrow("already in this browser");
		// A file of it is to be merged, once somebody has said who they are.
		const { project, merge } = await importProject(zip);
		expect(merge?.name).toBe(zip.name);
		expect(show(unpackBundle(merge?.zip ?? new Uint8Array()))).toEqual(show(theirs));
		expect(show(project.session.files())).toEqual(show(files));
		await project.close();
		expect(await stored(projectId)).toEqual(show(files));
	});

	it("refuses a project with a damaged file, of a newer version, or nothing", async () => {
		const files = newProject();
		const changed = (path: string, from: RegExp, to: string) =>
			files.map((f) =>
				f.path === path ? { path, bytes: bytes(text(f.bytes).replace(from, to)) } : f,
			);
		const version = /"version": "[\d.]+"/;
		const data = files[1]?.path ?? "";
		for (const [given, why] of [
			[changed(data, /\{/, "["), `${data}: `],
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

	it("starts over where writing its last file was interrupted", async () => {
		const { files, zip } = withCoder(newProject(), "Alex", 20);
		const projectId = await add(files);
		// The browser makes a file, empty, before it has its content.
		const last = (await directory(projectId)).put("project.json", "");
		expect(await kept()).toMatchObject({ projectId, name: null });
		await expect(openProject(projectId)).rejects.toThrow("no project.json");
		const { project, merge } = await importProject(zip);
		expect(merge).toBeNull();
		expect(show(project.session.files())).toEqual(show(files));
		await project.close();
		expect(last.content.length).toBe(0);
		expect((await kept()).name).toBe("Study");
	});

	it("says why it could not be stored, even if what is there cannot be deleted", async () => {
		const full = new DOMException("The quota has been exceeded.", "QuotaExceededError");
		const dir = Object.getPrototypeOf(opfs);
		const file = Object.getPrototypeOf(opfs.put("x", ""));
		const writing = vi.spyOn(file, "createWritable").mockRejectedValue(full);
		const removing = vi
			.spyOn(dir, "removeEntry")
			// Deleting what was there before is still fine.
			.mockRejectedValue(new Error("the browser was closed"));
		await expect(addProject(newProject())).rejects.toBe(full);
		writing.mockRestore();
		removing.mockRestore();
		expect((await kept()).name).toBeNull();
		await add(newProject());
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
		expect(projectId).toBe((await kept()).projectId);
		const details = await describeProject(await kept());
		expect(details).toMatchObject({ units: 2, coded: 0, codes: 1, created: T });
		expect(details.coders.map((c) => [c.name, c.coded])).toEqual([["Alex", 0]]);
		expect(details.changed).toBeGreaterThan(0);
	});
});

describe("where the browser refuses localStorage", () => {
	it("projects are added, opened, downloaded and removed all the same", async () => {
		const { files } = withCoder(newProject(), "Alex", 20);
		refuseLocalStorage();
		const projectId = await add(files);
		expect(rememberedIdentity(projectId)).toBeNull();
		await (await openProject(projectId)).close();
		await recordDownloaded(projectId, files);
		await downloadProject(await kept());
		expect(saved).toHaveLength(1);
		// It is not known that it was downloaded, so the app goes on asking: the safe side.
		expect(await undownloadedIn(await kept())).toHaveLength(1);
		forgetCopies(projectId);
		await removeProject(projectId);
		expect(await listWorkingCopies()).toEqual([]);
	});
});

describe("downloading a project that is not open", () => {
	const unpack = async () => {
		const [file] = saved;
		if (file === undefined || saved.length > 1) throw new Error("not exactly one file");
		return { name: file.name, files: unpackBundle(new Uint8Array(await file.blob.arrayBuffer())) };
	};

	it("gives all of it, and remembers that", async () => {
		const { id, files } = withCoder(newProject(), "Alex", 20);
		await add(files);
		expect(await undownloadedIn(await kept())).toEqual([id]);
		await downloadProject(await kept());
		const { name, files: given } = await unpack();
		expect(name).toMatch(/^study-\d{4}-\d\d-\d\d\.zip$/);
		expect(show(given)).toEqual(show(files));
		expect(await undownloadedIn(await kept())).toEqual([]);
	});

	it("gives the files as they are if this version cannot read them", async () => {
		const { id, files } = withCoder(newProject(), "Alex", 20);
		const projectId = await add(files);
		const dir = await directory(projectId);
		const newer = text(dir.file("project.json")?.content ?? new Uint8Array());
		dir.put("project.json", newer.replace(/"version": "[\d.]+"/, '"version": "99.0"'));
		await downloadProject(await kept());
		const [file] = saved;
		expect(file?.name).toBe(`${projectId}.zip`);
		// The core reads the paths before it refuses the version.
		const zip = new Uint8Array((await file?.blob.arrayBuffer()) ?? new ArrayBuffer(0));
		expect(() => unpackBundle(zip)).toThrow("newer than this one");
		for (const { path } of files) expect(text(zip)).toContain(path);
		// Nobody can say what of it is new, so it is not taken to be downloaded.
		expect(await undownloadedIn(await kept())).toEqual([id]);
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
		const { project, merge } = await importProject(zip);
		expect(merge).toBeNull();
		await project.close();
		expect(await undownloadedIn(await kept())).toEqual([]);
		await removeProject(project.projectId);
		await add(files);
		expect(await undownloadedIn(await kept())).toEqual([id]);
	});
});

describe("a project file", () => {
	it("lets go of the project if not all of it worked", async () => {
		const { files, zip } = withCoder(newProject(), "Alex", 20);
		const opened = vi.spyOn(pkg.Session, "open");
		const freed = vi.spyOn(pkg.Session.prototype, "free");
		const failing = vi.spyOn(crypto.subtle, "digest").mockRejectedValue(new Error("no digest"));
		await expect(importProject(zip)).rejects.toThrow("no digest");
		failing.mockRestore();
		expect(freed.mock.calls.length).toBe(opened.mock.calls.length);
		opened.mockRestore();
		freed.mockRestore();
		// It is there, and this tab does not hold it.
		const project = await openProject((await kept()).projectId);
		expect(show(project.session.files())).toEqual(show(files));
		await project.close();
	});

	it("is opened once if two tabs open it at once", async () => {
		const { zip } = withCoder(newProject(), "Alex", 20);
		const both = await Promise.allSettled([importProject(zip), importProject(zip)]);
		expect(both.map((r) => r.status).sort()).toEqual(["fulfilled", "rejected"]);
		const [refused] = both.flatMap((r) => (r.status === "rejected" ? [r.reason] : []));
		expect(String(refused)).toContain("another tab");
		const [opened] = both.flatMap((r) => (r.status === "fulfilled" ? [r.value] : []));
		expect(opened?.merge).toBeNull();
		await opened?.project.close();
	});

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
		for (const place of ["merges", "earlier", "pending"]) {
			opfs.put(`${place}/${projectId}/x.json`, "{}");
			opfs.put(`${place}/other/x.json`, "{}");
		}
		opfs.put("projects/other/project.json", '{"name":"Other"}');
		expect((await listWorkingCopies()).map((c) => c.name)).toEqual(["Other", "Study"]);
		rememberIdentity(projectId, id, 0);
		rememberIdentity("other", "bo", 0);
		await removeProject(projectId);
		expect((await listWorkingCopies()).map((c) => c.name)).toEqual(["Other"]);
		for (const place of ["projects", "merges", "earlier", "pending"])
			expect([...(await opfs.getDirectoryHandle(place)).children.keys()]).toEqual(["other"]);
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
