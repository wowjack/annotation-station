/**
 * One project's files in this browser (web/ARCHITECTURE.md §4): a directory of the
 * origin-private file system. It cannot delete anything.
 */
import type { ProjectFile } from "$lib/core";
import { isNotFound } from "$lib/errors";
import { writeWhole } from "./places";

export const PROJECT_FILE = "project.json";
const DATA = "data";
const CODERS = "coders";

/** The files in the directories of a project: called after an id (`docs/FORMATS.md` §1.3). */
const FILE = /^(data|coders)\/([a-z0-9_-]+)\.json$/;

/** The coder whose file `coders/<coder id>.json` is, or `null` for any other path. */
export function coderOfPath(path: string): string | null {
	const [, dir, id] = FILE.exec(path) ?? [];
	return dir === CODERS && id !== undefined ? id : null;
}

/** The directory (if any) and the name of a project file; an error for any other path. */
export function segments(path: string): [string | null, string] {
	if (path === PROJECT_FILE) return [null, path];
	const [, dir, id] = FILE.exec(path) ?? [];
	if (dir === undefined || id === undefined)
		throw new Error(`not a project file: ${JSON.stringify(path)}`);
	return [dir, `${id}.json`];
}

export class ProjectStore {
	constructor(private readonly root: FileSystemDirectoryHandle) {}

	private async fileHandle(path: string, create: boolean): Promise<FileSystemFileHandle> {
		const [dir, name] = segments(path);
		const parent = dir === null ? this.root : await this.root.getDirectoryHandle(dir, { create });
		return parent.getFileHandle(name, { create });
	}

	/** An empty file was never finished: it fails like one that is not there. */
	async read(path: string): Promise<Uint8Array> {
		const file = await (await this.fileHandle(path, false)).getFile();
		if (file.size === 0) throw new DOMException(`${path} is empty`, "NotFoundError");
		return new Uint8Array(await file.arrayBuffer());
	}

	/** Replaces the whole file, creating it (and its directory) if needed. */
	async write(path: string, bytes: Uint8Array): Promise<void> {
		await writeWhole(await this.fileHandle(path, true), bytes);
	}

	/** The finished files in one directory, by name; none if it does not exist. */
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
			const path = `${dir}/${name}`;
			// The browser's own copy of a file being written has another ending.
			if (entry.kind !== "file" || !FILE.test(path)) continue;
			const file = await (entry as FileSystemFileHandle).getFile();
			if (file.size > 0) out.push({ path, file });
		}
		return out.sort((a, b) => Number(a.path > b.path) - Number(a.path < b.path));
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
