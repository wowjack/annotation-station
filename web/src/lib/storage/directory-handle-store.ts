/**
 * `ProjectStore` over a directory handle (web/ARCHITECTURE.md §4.2). A picked folder and
 * the origin-private file system expose the same API, so one implementation serves both.
 */
import type { Dir, Entry, ProjectStore } from "./store";

/** The path segments of a project file, or an error for anything that is not one. */
export function segments(path: string): [] | [string] | [string, string] {
	const parts = path.split("/");
	const valid = (p: string) => p !== "" && p !== "." && p !== ".." && !p.includes("\\");
	if (parts.length > 2 || !parts.every(valid)) {
		throw new Error(`not a project file path: ${JSON.stringify(path)}`);
	}
	if (parts.length === 2 && !["data", "coders"].includes(parts[0] ?? "")) {
		throw new Error(`not a project directory: ${JSON.stringify(path)}`);
	}
	return parts as [string] | [string, string];
}

export class DirectoryHandleStore implements ProjectStore {
	constructor(
		private readonly root: FileSystemDirectoryHandle,
		readonly kind: "folder" | "opfs",
	) {}

	/** The underlying handle (for remembering recent projects). */
	get handle(): FileSystemDirectoryHandle {
		return this.root;
	}

	private async dir(name: Dir, create: boolean): Promise<FileSystemDirectoryHandle | null> {
		if (name === "") {
			return this.root;
		}
		try {
			return await this.root.getDirectoryHandle(name, { create });
		} catch (e) {
			if (!create && e instanceof DOMException && e.name === "NotFoundError") {
				return null;
			}
			throw e;
		}
	}

	async list(dir: Dir): Promise<Entry[]> {
		const handle = await this.dir(dir, false);
		if (handle === null) {
			return [];
		}
		const out: Entry[] = [];
		for await (const [name, entry] of handle.entries()) {
			if (entry.kind === "file") {
				const file = await (entry as FileSystemFileHandle).getFile();
				out.push({ name, size: file.size, modified: file.lastModified });
			}
		}
		return out.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
	}

	private async fileHandle(path: string, create: boolean): Promise<FileSystemFileHandle> {
		const parts = segments(path);
		if (parts.length === 0) {
			throw new Error("an empty path");
		}
		const name = parts[parts.length - 1] as string;
		const dir = parts.length === 2 ? await this.dir(parts[0] as Dir, create) : this.root;
		if (dir === null) {
			throw new DOMException(`${path} does not exist`, "NotFoundError");
		}
		return dir.getFileHandle(name, { create });
	}

	async read(path: string): Promise<Uint8Array> {
		const file = await (await this.fileHandle(path, false)).getFile();
		return new Uint8Array(await file.arrayBuffer());
	}

	async write(path: string, bytes: Uint8Array): Promise<void> {
		const handle = await this.fileHandle(path, true);
		// The browser writes to a swap file and replaces the target only on close(), so a
		// reader sees the old or the new content, never a mix.
		const writable = await handle.createWritable();
		try {
			await writable.write(bytes as Uint8Array<ArrayBuffer>);
			await writable.close();
		} catch (e) {
			await writable.abort().catch(() => {});
			throw e;
		}
	}
}
