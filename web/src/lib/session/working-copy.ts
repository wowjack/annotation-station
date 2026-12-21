/**
 * Bringing projects into this browser and removing them (web/ARCHITECTURE.md §10). What a
 * project folder or bundle holds is joined into the working copy by the core, so
 * importing never loses anything that is already there.
 */
import { combineProjects, type ProjectFile, Session, unpackBundle } from "$lib/core";
import { download } from "$lib/download";
import { deleteBackups } from "$lib/storage/backups";
import {
	coderOfPath,
	isCoderFile,
	PROJECT_FILE,
	type ProjectStore,
	UNITS_FILE,
} from "$lib/storage/store";
import { askToPersist, deleteWorkingCopy, workingCopy } from "$lib/storage/working-copies";
import { type Conversion, prepareConversion } from "./conversion";
import { recordDownloaded, recordProjectDownloaded } from "./downloads";
import { now } from "./entropy";
import { lockProject } from "./identity";
import { FolderError, NOT_A_PROJECT, type OpenedProject, openProject } from "./project";

/** More than any file of a project can usefully be; larger ones are not read at all. */
const MAX_FILE_BYTES = 500 * 1024 * 1024;

const IN_USE =
	"This project is open in another tab of this browser. Close it there first, then try again.";

async function read(file: File): Promise<Uint8Array> {
	if (file.size > MAX_FILE_BYTES)
		throw new FolderError(`${file.name} is larger than 500 MB, the most the app reads.`);
	return new Uint8Array(await file.arrayBuffer());
}

/** The project's files among those of a folder chosen with a directory input. */
export async function filesOfFolder(chosen: Iterable<File>): Promise<ProjectFile[]> {
	const out: ProjectFile[] = [];
	for (const file of chosen) {
		// The path starts with the name of the chosen folder.
		const path = file.webkitRelativePath.split("/").slice(1).join("/");
		if (path === PROJECT_FILE || path === UNITS_FILE || coderOfPath(path) !== null)
			out.push({ path, bytes: await read(file) });
	}
	return out;
}

export async function filesOfBundle(file: File): Promise<ProjectFile[]> {
	return unpackBundle(await read(file));
}

/** Merges two project files into a third. Reads the two and keeps nothing (SPEC §3.7). */
export async function combineBundles(
	first: File,
	second: File,
): Promise<ReturnType<typeof combineProjects>> {
	return combineProjects(
		{ name: first.name, bytes: await read(first) },
		{ name: second.name, bytes: await read(second) },
	);
}

const same = (a: Uint8Array, b: Uint8Array) =>
	a.length === b.length && a.every((byte, i) => byte === b[i]);

const isCoderPath = (path: string) => path.startsWith("coders/");

/** Every file of the working copy, or nothing if a first import was interrupted. */
async function filesOfCopy(store: ProjectStore | null): Promise<Map<string, Uint8Array>> {
	const out = new Map<string, Uint8Array>();
	const complete = (await store?.list(""))?.some((e) => e.name === PROJECT_FILE);
	if (store === null || !complete) return out;
	const coders = (await store.list("coders")).filter((e) => isCoderFile(e.name));
	for (const path of [PROJECT_FILE, UNITS_FILE, ...coders.map((e) => `coders/${e.name}`)])
		out.set(path, await store.read(path));
	return out;
}

/**
 * Which version of the formats a `project.json` the core has accepted is in, as numbers that
 * compare in release order: a number before 2.0, `"major.minor"` since (FORMATS §1.2).
 */
function versionOf(projectJson: Uint8Array): [number, number] {
	const { version } = JSON.parse(new TextDecoder().decode(projectJson)) as {
		version: number | string;
	};
	if (typeof version === "number") return [1, version];
	const [major, minor] = version.split(".").map(Number);
	return [major ?? 0, minor ?? 0];
}

const newer = (a: [number, number], b: [number, number]) =>
	a[0] !== b[0] ? a[0] > b[0] : a[1] > b[1];

/**
 * Joins a project's files into its working copy, creating it if needed, and opens it.
 * Coder files that are damaged are left out and named in `skipped`.
 *
 * The `project.json` just opened counts over the copy's: what it says the columns are for
 * can be changed by hand in the folder. Only one in an older format than the copy's does not,
 * since it may not say that at all. The units must be the same: codings refer to them.
 */
export async function importProject(files: ProjectFile[]): Promise<OpenedProject> {
	const given = new Map(files.map((f) => [f.path, f.bytes]));
	const projectJson = given.get(PROJECT_FILE);
	const unitsJson = given.get(UNITS_FILE);
	if (!projectJson || !unitsJson) throw new FolderError(NOT_A_PROJECT);
	const skipped: { name: string; why: string }[] = [];
	let store: ProjectStore;
	let conversion: Conversion | null = null;

	let session = Session.open(projectJson, unitsJson);
	try {
		const projectId = session.projectId();
		const release = await lockProject(projectId);
		if (release === null) throw new FolderError(IN_USE);
		try {
			const copy = await filesOfCopy(await workingCopy(projectId, false));
			const kept = copy.get(PROJECT_FILE);
			if (kept && newer(versionOf(kept), versionOf(projectJson))) {
				const older = session;
				session = Session.open(kept, unitsJson);
				older.free();
			}
			for (const [path, bytes] of given) {
				if (!isCoderPath(path)) continue;
				// Under another name than the copy's file, so that the core joins the two.
				const report = session.putFile(`imported/${path}`, bytes, now());
				if (report.status === "newer_version")
					throw new FolderError(`${path} was ${report.detail}.`);
				if (report.status !== "ok")
					skipped.push({ name: path, why: report.detail ?? report.status });
			}
			const outside = new Map(session.projectFiles().map((f) => [f.path, f.bytes]));

			for (const [path, bytes] of copy) {
				const imported = given.get(path);
				if (isCoderPath(path)) {
					// Never replace what cannot be read and so cannot be joined.
					const report = session.putFile(path, bytes, now());
					if (report.status !== "ok")
						throw new FolderError(`${path} in this browser cannot be read: ${report.detail}.`);
				} else if (path === UNITS_FILE && !(imported && same(imported, bytes))) {
					throw new FolderError(
						`This project is already in this browser with other units: its ${path} differs. Nothing was changed.`,
					);
				}
			}

			// Before anything is written over them, files of an earlier major version are kept.
			const inCopy = [...copy].map(([path, bytes]) => ({ path, bytes }));
			conversion = await prepareConversion(session, projectId, [...files, ...inCopy]);
			store = await workingCopy(projectId, true);
			askToPersist();
			const joined = session.projectFiles();
			// `project.json` goes last, so that an interrupted first import is not openable.
			joined.sort((a, b) => Number(a.path === PROJECT_FILE) - Number(b.path === PROJECT_FILE));
			for (const { path, bytes } of joined) {
				const before = copy.get(path);
				if (!before || !same(before, bytes)) await store.write(path, bytes);
			}
			for (const { path, bytes } of joined) {
				const coderId = coderOfPath(path);
				const there = outside.get(path);
				if (coderId !== null && there && same(there, bytes))
					await recordDownloaded(projectId, coderId, bytes);
			}
		} finally {
			release();
		}
	} finally {
		session.free();
	}
	return { ...(await openProject(store)), skipped, conversion };
}

/** Gives the whole project, as one `.zip`, to the browser to save. */
export async function downloadProject(store: ProjectStore): Promise<void> {
	const { session, projectId } = await openProject(store);
	try {
		download(session.export({ export: "bundle" }));
		await recordProjectDownloaded(projectId, session.projectFiles());
	} finally {
		session.free();
	}
}

/** Deletes a project's working copy and everything else this browser remembers of it. */
export async function removeProject(projectId: string): Promise<void> {
	const release = await lockProject(projectId);
	if (release === null) throw new FolderError(IN_USE);
	try {
		await deleteWorkingCopy(projectId);
		await deleteBackups(projectId);
		for (const key of Object.keys(localStorage)) {
			const [app, , id] = key.split("/");
			if (app === "annotation-station" && id === projectId) localStorage.removeItem(key);
		}
	} finally {
		release();
	}
}
