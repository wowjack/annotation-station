/**
 * The projects kept in this browser (web/ARCHITECTURE.md §4): one directory each in the
 * origin-private file system. This is the only module that can delete, and it can reach
 * nothing but those directories.
 */
import { isNotFound } from "$lib/errors";
import { PROJECT_FILE, ProjectStore } from "./project-store";

const PROJECTS = "projects";
/** Where version 2.0 kept the files of 1.x projects as they were, one directory per version. */
const ORIGINALS = "backups";

async function root(name: string): Promise<FileSystemDirectoryHandle> {
	return (await navigator.storage.getDirectory()).getDirectoryHandle(name, { create: true });
}

/** The directories in another, by name. */
async function directories(
	parent: FileSystemDirectoryHandle,
): Promise<[string, FileSystemDirectoryHandle][]> {
	const out: [string, FileSystemDirectoryHandle][] = [];
	for await (const [name, handle] of parent.entries())
		if (handle.kind === "directory") out.push([name, handle as FileSystemDirectoryHandle]);
	return out;
}

/** The place of a project that is kept in this browser. */
export async function workingCopy(projectId: string): Promise<ProjectStore> {
	return new ProjectStore(await (await root(PROJECTS)).getDirectoryHandle(projectId));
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
		await (await root(PROJECTS)).getDirectoryHandle(projectId, { create: true }),
	);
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
	const kept = new Map(await directories(await root(ORIGINALS)));
	const out: WorkingCopy[] = [];
	for (const [projectId, handle] of await directories(await root(PROJECTS))) {
		const store = new ProjectStore(handle);
		const versions = kept.get(projectId);
		const originals = versions ? await directories(versions) : [];
		out.push({
			projectId,
			name: await nameOf(store),
			store,
			originals: originals.map(([version, dir]) => ({ version, store: new ProjectStore(dir) })),
		});
	}
	return out.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? ""));
}

/** Deletes a project and everything kept with it. */
export async function deleteWorkingCopy(projectId: string): Promise<void> {
	for (const place of [PROJECTS, ORIGINALS]) {
		try {
			await (await root(place)).removeEntry(projectId, { recursive: true });
		} catch (e) {
			if (!isNotFound(e)) throw e;
		}
	}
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
