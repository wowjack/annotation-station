/**
 * Private working copies of projects (web/ARCHITECTURE.md §10): one directory per project
 * in the origin-private file system. This and `backups.ts` are the only modules that can delete, and it can
 * reach nothing but those directories, never a user's folder.
 */
import { DirectoryHandleStore } from "./directory-handle-store";
import { PROJECT_FILE } from "./store";

const ROOT = "projects";

function isNotFound(e: unknown): boolean {
	return e instanceof DOMException && e.name === "NotFoundError";
}

async function root(): Promise<FileSystemDirectoryHandle> {
	return (await navigator.storage.getDirectory()).getDirectoryHandle(ROOT, { create: true });
}

/** The working copy of a project, or `null` if there is none and `create` is false. */
export async function workingCopy(projectId: string, create: true): Promise<DirectoryHandleStore>;
export async function workingCopy(
	projectId: string,
	create: false,
): Promise<DirectoryHandleStore | null>;
export async function workingCopy(
	projectId: string,
	create: boolean,
): Promise<DirectoryHandleStore | null> {
	try {
		return new DirectoryHandleStore(
			await (await root()).getDirectoryHandle(projectId, { create }),
			"opfs",
		);
	} catch (e) {
		if (!create && isNotFound(e)) return null;
		throw e;
	}
}

export interface WorkingCopy {
	projectId: string;
	/** `null` if opening it for the first time was interrupted: it can only be removed. */
	name: string | null;
	store: DirectoryHandleStore;
}

/** The name in `project.json`, only to label the list; the core checks the file on opening. */
async function nameOf(store: DirectoryHandleStore): Promise<string | null> {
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
	for await (const [projectId, handle] of (await root()).entries()) {
		if (handle.kind !== "directory") continue;
		const store = new DirectoryHandleStore(handle as FileSystemDirectoryHandle, "opfs");
		out.push({ projectId, name: await nameOf(store), store });
	}
	return out.sort((a, b) => (a.name ?? "").localeCompare(b.name ?? ""));
}

/** Deletes a working copy and everything in it. */
export async function deleteWorkingCopy(projectId: string): Promise<void> {
	await (await root()).removeEntry(projectId, { recursive: true });
}

/** Asks the browser not to evict stored data under pressure. It may refuse, or ask the user. */
export function askToPersist(): void {
	void navigator.storage.persist?.().catch(() => {});
}
