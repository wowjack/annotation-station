/**
 * Where this browser keeps projects and what belongs to them (web/ARCHITECTURE.md §4): places in
 * the origin-private file system, in each of which every project has a directory of its own.
 */
import { isNotFound } from "$lib/errors";

/** The files of each project. */
export const PROJECTS = "projects";
/** A project as it is to be, in one file, on its way into `projects`. */
export const PENDING = "pending";
/** The file that each coder is merging, and what they decided about it. */
export const MERGES = "merges";
/** Projects as they were before a merge. */
export const EARLIER = "earlier";

/** All of them. The project itself goes last: until it is gone, removing it can be tried again. */
export const PLACES = [PENDING, MERGES, EARLIER, PROJECTS] as const;
export type Place = (typeof PLACES)[number];

/** The directory at a path, made if it is not there. */
export async function makeDirectory(place: Place, ...path: string[]) {
	let handle = await navigator.storage.getDirectory();
	for (const name of [place, ...path])
		handle = await handle.getDirectoryHandle(name, { create: true });
	return handle;
}

/** The directory at a path; `null` if it is not there. */
export async function findDirectory(
	place: Place,
	...path: string[]
): Promise<FileSystemDirectoryHandle | null> {
	let handle = await navigator.storage.getDirectory();
	try {
		for (const name of [place, ...path]) handle = await handle.getDirectoryHandle(name);
	} catch (e) {
		if (isNotFound(e)) return null;
		throw e;
	}
	return handle;
}

/** The directories in another, by name. */
export async function directoriesIn(
	parent: FileSystemDirectoryHandle,
): Promise<[string, FileSystemDirectoryHandle][]> {
	const out: [string, FileSystemDirectoryHandle][] = [];
	for await (const [name, handle] of parent.entries())
		if (handle.kind === "directory") out.push([name, handle as FileSystemDirectoryHandle]);
	return out;
}

/** Replaces a whole file: whoever reads it gets the old or the new content, never a mix. */
export async function writeWhole(handle: FileSystemFileHandle, bytes: Uint8Array): Promise<void> {
	// The browser writes to a copy and replaces the file only on close().
	const writable = await handle.createWritable();
	try {
		await writable.write(bytes as Uint8Array<ArrayBuffer>);
		await writable.close();
	} catch (e) {
		await writable.abort().catch(() => {});
		throw e;
	}
}

/** Deletes a file or directory, if it is there. */
export async function removeFrom(parent: FileSystemDirectoryHandle, name: string): Promise<void> {
	try {
		await parent.removeEntry(name, { recursive: true });
	} catch (e) {
		if (!isNotFound(e)) throw e;
	}
}
