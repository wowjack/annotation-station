/**
 * Storage interfaces (web/ARCHITECTURE.md §4.1). There is deliberately no delete
 * operation: nothing that can reach a user's folder is able to delete.
 */
import type { ProjectFile } from "$lib/core";
import { isNotFound } from "$lib/errors";

export interface Entry {
	name: string;
	size: number;
	/** Last modification time, ms since the Unix epoch. */
	modified: number;
}

export type Dir = "" | "data" | "coders";

export const PROJECT_FILE = "project.json";
export const UNITS_FILE = "data/units.json";

/** A project folder: a real one, or a private one inside the browser. */
export interface ProjectStore {
	readonly kind: "folder" | "opfs";
	/** Files only, not recursive; a missing directory lists as empty. */
	list(dir: Dir): Promise<Entry[]>;
	read(path: string): Promise<Uint8Array>;
	/** Replaces the whole file, creating it (and its directory) if needed. */
	write(path: string, bytes: Uint8Array): Promise<void>;
}

/** What the sync driver receives: read coder files, write exactly one. */
export interface SessionStore {
	listCoderFiles(): Promise<Entry[]>;
	readCoderFile(name: string): Promise<Uint8Array>;
	/** Bound to `coders/<me>.json`. */
	writeOwn(bytes: Uint8Array): Promise<void>;
}

/** Files of `coders/` that count (FORMATS §5.1): `*.json`, not starting with `.` or `~`. */
export function isCoderFile(name: string): boolean {
	return (
		name.endsWith(".json") &&
		!name.startsWith(".") &&
		!name.startsWith("~") &&
		!name.includes("/") &&
		!name.includes("\\")
	);
}

/** The coder whose file `coders/<coder id>.json` is, or `null` for any other path. */
export function coderOfPath(path: string): string | null {
	const name = path.startsWith("coders/") ? path.slice("coders/".length) : "";
	return isCoderFile(name) ? name.slice(0, -".json".length) : null;
}

/** Whether the path is one of a coder file in a project folder. */
export const isCoderPath = (path: string) => coderOfPath(path) !== null;

export async function listCoderFiles(store: ProjectStore): Promise<Entry[]> {
	return (await store.list("coders")).filter((e) => isCoderFile(e.name));
}

/** Every file of the project in `store`; one that is not there is left out. */
export async function readProjectFiles(store: ProjectStore): Promise<ProjectFile[]> {
	const coders = await listCoderFiles(store);
	const out: ProjectFile[] = [];
	for (const path of [PROJECT_FILE, UNITS_FILE, ...coders.map((e) => `coders/${e.name}`)]) {
		try {
			out.push({ path, bytes: await store.read(path) });
		} catch (e) {
			if (!isNotFound(e)) throw e;
		}
	}
	return out;
}

/** A `SessionStore` that can write `coders/<coderId>.json` and nothing else. */
export function narrow(store: ProjectStore, coderId: string): SessionStore {
	const own = `${coderId}.json`;
	if (!isCoderFile(own)) {
		throw new Error(`not a coder file name: ${own}`);
	}
	return {
		listCoderFiles: () => listCoderFiles(store),
		readCoderFile(name: string) {
			if (!isCoderFile(name)) {
				return Promise.reject(new Error(`not a coder file name: ${name}`));
			}
			return store.read(`coders/${name}`);
		},
		writeOwn(bytes: Uint8Array) {
			return store.write(`coders/${own}`, bytes);
		},
	};
}
