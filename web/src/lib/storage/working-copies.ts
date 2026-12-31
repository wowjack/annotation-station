/**
 * The projects kept in this browser (web/ARCHITECTURE.md §4): their files, and removing them with
 * all that is kept beside them.
 */
import type { ProjectFile } from "$lib/core";
import { isNotFound } from "$lib/errors";
import {
	directoriesIn,
	findDirectory,
	makeDirectory,
	PLACES,
	PROJECTS,
	removeFrom,
} from "./places";
import { PROJECT_FILE, ProjectStore, segments } from "./project-store";

/** The place of a project that is kept in this browser. */
export async function workingCopy(projectId: string): Promise<ProjectStore> {
	return new ProjectStore(await directoryOf(projectId));
}

async function directoryOf(projectId: string): Promise<FileSystemDirectoryHandle> {
	const directory = await findDirectory(PROJECTS, projectId);
	if (directory === null) throw new Error("This project is no longer in this browser.");
	return directory;
}

/**
 * Whether a project is kept here. An interrupted copy, whose `project.json` is missing or was never
 * finished, is not.
 */
export async function hasWorkingCopy(projectId: string): Promise<boolean> {
	const directory = await findDirectory(PROJECTS, projectId);
	return directory !== null && (await nameOf(new ProjectStore(directory))) !== null;
}

/** An empty place for a new project. */
export async function createWorkingCopy(projectId: string): Promise<ProjectStore> {
	await deleteWorkingCopy(projectId);
	return new ProjectStore(await makeDirectory(PROJECTS, projectId));
}

/**
 * Puts these files in the place of all files of a project. If it is interrupted, only some of them
 * are: whoever calls this has to see to it that it is done again (§5.5).
 */
export async function replaceFiles(projectId: string, files: ProjectFile[]): Promise<void> {
	const directory = await directoryOf(projectId);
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
	const out: WorkingCopy[] = [];
	const projects = await findDirectory(PROJECTS);
	for (const [projectId, handle] of projects ? await directoriesIn(projects) : []) {
		const store = new ProjectStore(handle);
		out.push({ projectId, name: await nameOf(store), store });
	}
	return out.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? ""));
}

/** Deletes a project and everything kept beside it. */
export async function deleteWorkingCopy(projectId: string): Promise<void> {
	for (const place of PLACES) {
		const directory = await findDirectory(place);
		if (directory !== null) await removeFrom(directory, projectId);
	}
}

/** Asks the browser not to evict stored data under pressure. It may refuse, or ask the user. */
export function askToPersist(): void {
	void navigator.storage.persist?.().catch(() => {});
}
