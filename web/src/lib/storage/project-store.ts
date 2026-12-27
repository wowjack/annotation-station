/**
 * One project's files in this browser (web/ARCHITECTURE.md §4): a directory of the
 * origin-private file system. It cannot delete anything.
 */
import type { ProjectFile } from "$lib/core";
import { isNotFound } from "$lib/errors";

export const PROJECT_FILE = "project.json";
const DATA = "data";
const CODERS = "coders";

/** The coder whose file `coders/<coder id>.json` is, or `null` for any other path. */
export function coderOfPath(path: string): string | null {
	return /^coders\/([^/]+)\.json$/.exec(path)?.[1] ?? null;
}

/** The directory (if any) and the name of a project file; an error for any other path. */
export function segments(path: string): [string | null, string] {
	const parts = path.split("/");
	const valid = (p: string) => p !== "" && p !== "." && p !== ".." && !p.includes("\\");
	const [first, second] = parts as [string, string | undefined];
	if (parts.length > 2 || !parts.every(valid))
		throw new Error(`not a project file path: ${JSON.stringify(path)}`);
	if (second === undefined) return [null, first];
	if (first !== DATA && first !== CODERS)
		throw new Error(`not a project directory: ${JSON.stringify(path)}`);
	return [first, second];
}

export class ProjectStore {
	constructor(private readonly root: FileSystemDirectoryHandle) {}

	private async fileHandle(path: string, create: boolean): Promise<FileSystemFileHandle> {
		const [dir, name] = segments(path);
		const parent = dir === null ? this.root : await this.root.getDirectoryHandle(dir, { create });
		return parent.getFileHandle(name, { create });
	}

	async read(path: string): Promise<Uint8Array> {
		const file = await (await this.fileHandle(path, false)).getFile();
		return new Uint8Array(await file.arrayBuffer());
	}

	/** Replaces the whole file, creating it (and its directory) if needed. */
	async write(path: string, bytes: Uint8Array): Promise<void> {
		const handle = await this.fileHandle(path, true);
		// The browser writes to a copy and replaces the file only on close(), so a reader
		// sees the old or the new content, never a mix.
		const writable = await handle.createWritable();
		try {
			await writable.write(bytes as Uint8Array<ArrayBuffer>);
			await writable.close();
		} catch (e) {
			await writable.abort().catch(() => {});
			throw e;
		}
	}

	/** The `.json` files in one directory, by name; none if it does not exist. */
	private async list(dir: string): Promise<{ path: string; file: File }[]> {
		let handle: FileSystemDirectoryHandle;
		try {
			handle = await this.root.getDirectoryHandle(dir);
		} catch (e) {
			if (isNotFound(e)) return [];
			throw e;
		}
		const out: { path: string; file: File }[] = [];
		for await (const [name, entry] of handle.entries()) {
			// The browser's own copy of a file being written has another ending.
			if (entry.kind !== "file" || !name.endsWith(".json")) continue;
			const file = await (entry as FileSystemFileHandle).getFile();
			out.push({ path: `${dir}/${name}`, file });
		}
		return out.sort((a, b) => (a.path < b.path ? -1 : 1));
	}

	/** Every file of the project; none if there is no `project.json`. */
	async files(): Promise<ProjectFile[]> {
		let info: Uint8Array;
		try {
			info = await this.read(PROJECT_FILE);
		} catch (e) {
			if (isNotFound(e)) return [];
			throw e;
		}
		const out: ProjectFile[] = [{ path: PROJECT_FILE, bytes: info }];
		for (const { path, file } of [...(await this.list(DATA)), ...(await this.list(CODERS))])
			out.push({ path, bytes: new Uint8Array(await file.arrayBuffer()) });
		return out;
	}

	/** When a coder's file was last written, in ms since the Unix epoch, if there is one. */
	async lastSaved(): Promise<number | null> {
		const written = (await this.list(CODERS)).map((c) => c.file.lastModified);
		return written.length > 0 ? Math.max(...written) : null;
	}
}
