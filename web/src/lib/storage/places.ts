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
/** Where version 2.0 kept the files of 1.x projects as they were, one directory per version. */
export const ORIGINALS = "backups";

/** All of them. The project itself goes last: until it is gone, removing it can be tried again. */
export const PLACES = [PENDING, MERGES, EARLIER, ORIGINALS, PROJECTS] as const;
export type Place = (typeof PLACES)[number];

export async function rootOf(place: Place): Promise<FileSystemDirectoryHandle> {
	return (await navigator.storage.getDirectory()).getDirectoryHandle(place, { create: true });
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
