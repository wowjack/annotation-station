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
 * Keeps `files` under `version`, beside what is kept there already. A coder file that differs
 * from the one kept under its name is kept under a name of its own, `<name> (2).json` and so
 * on, so that the app joins them when the copy is opened; `project.json` and
 * `data/units.json` are kept as first seen.
 */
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
	for (const file of files) {
		const coder = file.path.startsWith("coders/");
		const stem = file.path.replace(/\.json$/, "");
		for (let n = 1; ; n++) {
			const path = n === 1 ? file.path : `${stem} (${n}).json`;
			const there = await readOrNull(store, path);
			if (there === null) {
				await store.write(path, file.bytes);
				break;
			}
			if (same(there, file.bytes) || !coder) break;
		}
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
		out.push({
			version,
			files: async () => {
				const coders = (await store.list("coders")).filter((e) => isCoderFile(e.name));
				const paths = [PROJECT_FILE, UNITS_FILE, ...coders.map((e) => `coders/${e.name}`)];
				return Promise.all(paths.map(async (path) => ({ path, bytes: await store.read(path) })));
			},
		});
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
