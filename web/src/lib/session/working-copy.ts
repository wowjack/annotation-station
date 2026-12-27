/**
 * Bringing projects into this browser and removing them (web/ARCHITECTURE.md §10). What a
 * project folder or bundle holds is joined into the working copy by the core, so
 * importing never loses anything that is already there.
 */
import { sameBytes } from "$lib/bytes";
import {
	combineProjects,
	isNewerProjectJson,
	type ProjectFile,
	Session,
	unpackBundle,
} from "$lib/core";
import { download } from "$lib/download";
import { deleteBackups } from "$lib/storage/backups";
import {
	coderOfPath,
	isCoderPath,
	PROJECT_FILE,
	type ProjectStore,
	readProjectFiles,
	UNITS_FILE,
} from "$lib/storage/store";
import { askToPersist, deleteWorkingCopy, workingCopy } from "$lib/storage/working-copies";
import { IMPORTED, prepareConversion } from "./conversion";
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

/** Files by their path in the project folder. */
type Files = Map<string, Uint8Array>;

const byPath = (files: ProjectFile[]): Files => new Map(files.map((f) => [f.path, f.bytes]));

/** Runs `work` while no other tab has the project open, or refuses. */
async function whileLocked<T>(projectId: string, work: () => Promise<T>): Promise<T> {
	const release = await lockProject(projectId);
	if (release === null) throw new FolderError(IN_USE);
	try {
		return await work();
	} finally {
		release();
	}
}

/** Every file of the working copy, or nothing if a first import was interrupted. */
async function filesOfCopy(projectId: string): Promise<ProjectFile[]> {
	const store = await workingCopy(projectId, false);
	const files = store === null ? [] : await readProjectFiles(store);
	return files.some((f) => f.path === PROJECT_FILE) ? files : [];
}

/** Reads the coder files being brought in. Returns the damaged ones, which are left out. */
function readImported(session: Session, given: Files): { name: string; why: string }[] {
	const skipped: { name: string; why: string }[] = [];
	for (const [path, bytes] of given) {
		if (!isCoderPath(path)) continue;
		const report = session.putFile(`${IMPORTED}${path}`, bytes, now());
		if (report.status === "newer_version") throw new FolderError(`${path} was ${report.detail}.`);
		if (report.status !== "ok") skipped.push({ name: path, why: report.detail ?? report.status });
	}
	return skipped;
}

/** Reads the copy's coder files. Never replaces what cannot be read and so cannot be joined. */
function readCopy(session: Session, copy: Files): void {
	for (const [path, bytes] of copy) {
		if (!isCoderPath(path)) continue;
		const report = session.putFile(path, bytes, now());
		if (report.status !== "ok")
			throw new FolderError(`${path} in this browser cannot be read: ${report.detail}.`);
	}
}

/** Writes the joined files over the copy's, creating it if needed. */
async function writeCopy(projectId: string, joined: Files, copy: Files): Promise<ProjectStore> {
	const store = await workingCopy(projectId, true);
	askToPersist();
	// `project.json` goes last, so that an interrupted first import is not openable.
	const ordered = [...joined].sort(
		([a], [b]) => Number(a === PROJECT_FILE) - Number(b === PROJECT_FILE),
	);
	for (const [path, bytes] of ordered) {
		const before = copy.get(path);
		if (!before || !sameBytes(before, bytes)) await store.write(path, bytes);
	}
	return store;
}

/** Remembers which coders' work the files brought in hold in full: that need not be downloaded. */
async function recordOutside(projectId: string, joined: Files, outside: Files): Promise<void> {
	for (const [path, bytes] of joined) {
		const coderId = coderOfPath(path);
		const there = outside.get(path);
		if (coderId !== null && there && sameBytes(there, bytes))
			await recordDownloaded(projectId, coderId, bytes);
	}
}

function projectIdOf(projectJson: Uint8Array, unitsJson: Uint8Array): string {
	const session = Session.open(projectJson, unitsJson);
	try {
		return session.projectId();
	} finally {
		session.free();
	}
}

/**
 * Joins a project's files into its working copy, creating it if needed, and opens it.
 * Coder files that are damaged are left out and named in `skipped`.
 *
 * The `project.json` just opened counts over the copy's: what it says the columns are for
 * can be changed by hand in the folder. Only one in an older format than the copy's does not,
 * since it may not say that at all. The units must be the same: codings refer to them.
 */
export async function importProject(files: ProjectFile[]): Promise<OpenedProject> {
	const given = byPath(files);
	const projectJson = given.get(PROJECT_FILE);
	const unitsJson = given.get(UNITS_FILE);
	if (!projectJson || !unitsJson) throw new FolderError(NOT_A_PROJECT);
	const projectId = projectIdOf(projectJson, unitsJson);

	const { store, skipped, conversion } = await whileLocked(projectId, async () => {
		const copyFiles = await filesOfCopy(projectId);
		const copy = byPath(copyFiles);
		const units = copy.get(UNITS_FILE);
		if (units && !sameBytes(units, unitsJson)) {
			throw new FolderError(
				`This project is already in this browser with other units: its ${UNITS_FILE} differs. Nothing was changed.`,
			);
		}
		const kept = copy.get(PROJECT_FILE);
		const newest = kept && isNewerProjectJson(kept, projectJson) ? kept : projectJson;
		const session = Session.open(newest, unitsJson);
		try {
			const skipped = readImported(session, given);
			const outside = byPath(session.projectFiles());
			readCopy(session, copy);
			// Before anything is written over them, files of an earlier major version are kept.
			const imported = files.map((f) => ({ ...f, path: `${IMPORTED}${f.path}` }));
			const conversion = await prepareConversion(session, projectId, [...imported, ...copyFiles]);
			const joined = byPath(session.projectFiles());
			const store = await writeCopy(projectId, joined, copy);
			await recordOutside(projectId, joined, outside);
			return { store, skipped, conversion };
		} finally {
			session.free();
		}
	});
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
	await whileLocked(projectId, async () => {
		await deleteWorkingCopy(projectId);
		await deleteBackups(projectId);
		for (const key of Object.keys(localStorage)) {
			const [app, , id] = key.split("/");
			if (app === "annotation-station" && id === projectId) localStorage.removeItem(key);
		}
	});
}
