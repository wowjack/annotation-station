/**
 * Whole files that are kept beside a project (web/ARCHITECTURE.md §4.2), by name. The directory is
 * made with the first one.
 */
import { isNotFound } from "$lib/errors";
import { type Place, removeFrom, rootOf, writeWhole } from "./places";

export class Shelf {
	/** `path`: the project's id, and what is in its directory, if anything. */
	constructor(
		private readonly place: Exclude<Place, "projects">,
		private readonly path: string[],
	) {}

	/** The directory; `null` if there is none and none is to be made. */
	private async directory(create: boolean): Promise<FileSystemDirectoryHandle | null> {
		let handle = await rootOf(this.place);
		try {
			for (const name of this.path) handle = await handle.getDirectoryHandle(name, { create });
		} catch (e) {
			if (!create && isNotFound(e)) return null;
			throw e;
		}
		return handle;
	}

	/** A file; `null` if there is none. An empty one was never finished, and is none either. */
	async read(name: string): Promise<Uint8Array | null> {
		const directory = await this.directory(false);
		if (directory === null) return null;
		try {
			const file = await (await directory.getFileHandle(name)).getFile();
			return file.size === 0 ? null : new Uint8Array(await file.arrayBuffer());
		} catch (e) {
			if (isNotFound(e)) return null;
			throw e;
		}
	}

	async write(name: string, bytes: Uint8Array): Promise<void> {
		const directory = (await this.directory(true)) as FileSystemDirectoryHandle;
		await writeWhole(await directory.getFileHandle(name, { create: true }), bytes);
	}

	/** Deletes a file, if it is there. */
	async remove(name: string): Promise<void> {
		const directory = await this.directory(false);
		if (directory !== null) await removeFrom(directory, name);
	}

	/** What there is to read. */
	async names(): Promise<string[]> {
		const directory = await this.directory(false);
		const out: string[] = [];
		if (directory === null) return out;
		for await (const [name, handle] of directory.entries()) {
			if (handle.kind !== "file") continue;
			if ((await (handle as FileSystemFileHandle).getFile()).size > 0) out.push(name);
		}
		return out;
	}
}
