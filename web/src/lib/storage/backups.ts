/**
 * The files of projects as they were before this app converted them from an earlier major
 * version (docs/VERSIONING.md, web/ARCHITECTURE.md §10): `backups/<project id>/<version>/` in
 * the origin-private file system, laid out like a project folder. Like `working-copies.ts`,
 * this module reaches nothing but its own directories.
 */
import type { ProjectFile } from "$lib/core";
import { DirectoryHandleStore } from "./directory-handle-store";
import { isCoderFile, PROJECT_FILE, UNITS_FILE } from "./store";

const ROOT = "backups";

function isNotFound(e: unknown): boolean {
	return e instanceof DOMException && e.name === "NotFoundError";
}

async function projectDir(
	projectId: string,
	create: boolean,
): Promise<FileSystemDirectoryHandle | null> {
	try {
		const root = await (await navigator.storage.getDirectory()).getDirectoryHandle(ROOT, {
			create,
		});
		return await root.getDirectoryHandle(projectId, { create });
	} catch (e) {
		if (!create && isNotFound(e)) return null;
		throw e;
	}
}

const same = (a: Uint8Array, b: Uint8Array) =>
	a.length === b.length && a.every((byte, i) => byte === b[i]);

async function readOrNull(store: DirectoryHandleStore, path: string): Promise<Uint8Array | null> {
	try {
		return await store.read(path);
	} catch (e) {
		if (isNotFound(e)) return null;
		throw e;
	}
}

/**
 * `files` as they can lie beside each other in one folder. A copy of a file already there is
 * left out. A coder file that differs from the one of its name gets a name of its own,
 * `<name> (2).json` and so on, so that the app joins them when the folder is opened;
 * `project.json` and `data/units.json` stay as first seen.
 */
export function sideBySide(files: ProjectFile[]): ProjectFile[] {
	const out = new Map<string, Uint8Array>();
	for (const { path, bytes } of files) {
		const stem = path.replace(/\.json$/, "");
		for (let n = 1; ; n++) {
			const name = n === 1 ? path : `${stem} (${n}).json`;
			const there = out.get(name);
			if (!there) {
				out.set(name, bytes);
				break;
			}
			if (same(there, bytes) || !path.startsWith("coders/")) break;
		}
	}
	return [...out].map(([path, bytes]) => ({ path, bytes }));
}

/** Every file kept in `store`. A copy that was interrupted may lack some. */
async function filesIn(store: DirectoryHandleStore): Promise<ProjectFile[]> {
	const coders = (await store.list("coders")).filter((e) => isCoderFile(e.name));
	const out: ProjectFile[] = [];
	for (const path of [PROJECT_FILE, UNITS_FILE, ...coders.map((e) => `coders/${e.name}`)]) {
		const bytes = await readOrNull(store, path);
		if (bytes !== null) out.push({ path, bytes });
	}
	return out;
}

/** Keeps `files` under `version`, beside what is kept there already (`sideBySide`). */
export async function keepOriginals(
	projectId: string,
	version: string,
	files: ProjectFile[],
): Promise<void> {
	const dir = await projectDir(projectId, true);
	if (dir === null) throw new Error("no storage for the original files");
	const store = new DirectoryHandleStore(
		await dir.getDirectoryHandle(version, { create: true }),
		"opfs",
	);
	const there = await filesIn(store);
	const known = new Set(there.map((f) => f.path));
	for (const { path, bytes } of sideBySide([...there, ...files])) {
		if (!known.has(path)) await store.write(path, bytes);
	}
}

/** Kept originals of a project, one entry per version they were in. */
export interface Backup {
	version: string;
	files: () => Promise<ProjectFile[]>;
}

export async function listBackups(projectId: string): Promise<Backup[]> {
	const dir = await projectDir(projectId, false);
	if (dir === null) return [];
	const out: Backup[] = [];
	for await (const [version, handle] of dir.entries()) {
		if (handle.kind !== "directory") continue;
		const store = new DirectoryHandleStore(handle as FileSystemDirectoryHandle, "opfs");
		out.push({ version, files: () => filesIn(store) });
	}
	// By version: 1.x, 2.0, 2.9, 2.10, 10.0.
	return out.sort((a, b) => a.version.localeCompare(b.version, "en", { numeric: true }));
}

/** Deletes the originals kept from `version`, or every one of the project's if absent. */
export async function deleteBackups(projectId: string, version?: string): Promise<void> {
	if (version === undefined) {
		const root = await (await navigator.storage.getDirectory()).getDirectoryHandle(ROOT, {
			create: true,
		});
		await root.removeEntry(projectId, { recursive: true }).catch((e: unknown) => {
			if (!isNotFound(e)) throw e;
		});
		return;
	}
	const dir = await projectDir(projectId, false);
	await dir?.removeEntry(version, { recursive: true }).catch((e: unknown) => {
		if (!isNotFound(e)) throw e;
	});
}
