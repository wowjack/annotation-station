/**
 * The projects kept in this browser (web/ARCHITECTURE.md §4): their files, and removing them with
 * all that is kept beside them.
 */
import type { ProjectFile } from "$lib/core";
import { isNotFound } from "$lib/errors";
import { directoriesIn, ORIGINALS, PLACES, PROJECTS, removeFrom, rootOf } from "./places";
import { PROJECT_FILE, ProjectStore, segments } from "./project-store";

/** The place of a project that is kept in this browser. */
export async function workingCopy(projectId: string): Promise<ProjectStore> {
	return new ProjectStore(await (await rootOf(PROJECTS)).getDirectoryHandle(projectId));
}

/** Whether a project is kept here. An interrupted copy, which has no `project.json`, is not. */
export async function hasWorkingCopy(projectId: string): Promise<boolean> {
	try {
		await (await workingCopy(projectId)).read(PROJECT_FILE);
		return true;
	} catch (e) {
		if (isNotFound(e)) return false;
		throw e;
	}
}

/** An empty place for a new project. */
export async function createWorkingCopy(projectId: string): Promise<ProjectStore> {
	await deleteWorkingCopy(projectId);
	return new ProjectStore(
		await (await rootOf(PROJECTS)).getDirectoryHandle(projectId, { create: true }),
	);
}

/**
 * Puts these files in the place of all files of a project. If it is interrupted, only some of them
 * are: whoever calls this has to see to it that it is done again (§5.5).
 */
export async function replaceFiles(projectId: string, files: ProjectFile[]): Promise<void> {
	const directory = await (await rootOf(PROJECTS)).getDirectoryHandle(projectId);
	const store = new ProjectStore(directory);
	for (const { path, bytes } of files) await store.write(path, bytes);
	const kept = new Set(files.map((f) => f.path));
	for (const { path } of await store.files()) {
		if (kept.has(path)) continue;
		const [parent, name] = segments(path);
		await removeFrom(
			parent === null ? directory : await directory.getDirectoryHandle(parent),
			name,
		);
	}
}

export interface WorkingCopy {
	projectId: string;
	/** `null` if bringing it in was interrupted: it can only be removed. */
	name: string | null;
	store: ProjectStore;
	/** The files version 2.0 kept when it converted the project, by the version they are of. */
	originals: { version: string; store: ProjectStore }[];
}

/** The name in `project.json`, only to label the list; the core checks the file on opening. */
async function nameOf(store: ProjectStore): Promise<string | null> {
	let bytes: Uint8Array;
	try {
		bytes = await store.read(PROJECT_FILE);
	} catch (e) {
		if (isNotFound(e)) return null;
		throw e;
	}
	try {
		const { name } = JSON.parse(new TextDecoder().decode(bytes)) as { name?: unknown };
		if (typeof name === "string") return name;
	} catch {
		// Damaged: opening it says how.
	}
	return "(unreadable project)";
}

export async function listWorkingCopies(): Promise<WorkingCopy[]> {
	const kept = new Map(await directoriesIn(await rootOf(ORIGINALS)));
	const out: WorkingCopy[] = [];
	for (const [projectId, handle] of await directoriesIn(await rootOf(PROJECTS))) {
		const store = new ProjectStore(handle);
		const versions = kept.get(projectId);
		const originals = versions ? await directoriesIn(versions) : [];
		out.push({
			projectId,
			name: await nameOf(store),
			store,
			originals: originals.map(([version, dir]) => ({ version, store: new ProjectStore(dir) })),
		});
	}
	return out.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? ""));
}

/** Deletes a project and everything kept beside it. */
export async function deleteWorkingCopy(projectId: string): Promise<void> {
	for (const place of PLACES) await removeFrom(await rootOf(place), projectId);
}

/**
 * Forgets the folders that versions before 3.0 worked in: with their handles, those could be
 * opened again.
 */
export function forgetFolders(): void {
	try {
		indexedDB.deleteDatabase("annotation-station");
	} catch {
		// The browser gives this page no database: there is nothing to forget.
	}
}

/** Asks the browser not to evict stored data under pressure. It may refuse, or ask the user. */
export function askToPersist(): void {
	void navigator.storage.persist?.().catch(() => {});
}
