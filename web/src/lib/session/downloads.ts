/**
 * Whether a coder's work exists outside this browser (web/ARCHITECTURE.md §10): a SHA-256
 * of their file as last downloaded, or as last found in an imported project. Only the
 * digest is kept, in `localStorage`.
 */
import type { ProjectFile } from "$lib/core";
import { coderOfPath, type ProjectStore } from "$lib/storage/store";

const key = (projectId: string, coderId: string) =>
	`annotation-station/downloaded/${projectId}/${coderId}`;

async function digest(bytes: Uint8Array): Promise<string> {
	const hash = await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>);
	return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** These bytes of the coder's file are now outside this browser. */
export async function recordDownloaded(
	projectId: string,
	coderId: string,
	bytes: Uint8Array,
): Promise<void> {
	const value = await digest(bytes);
	try {
		localStorage.setItem(key(projectId, coderId), value);
	} catch {
		// Storage refused: the app keeps asking to download, which is the safe side.
	}
}

/** A whole project, with the coder files among these, is now outside this browser. */
export async function recordProjectDownloaded(
	projectId: string,
	files: ProjectFile[],
): Promise<void> {
	for (const { path, bytes } of files) {
		const coderId = coderOfPath(path);
		if (coderId !== null) await recordDownloaded(projectId, coderId, bytes);
	}
}

export async function isDownloaded(
	projectId: string,
	coderId: string,
	bytes: Uint8Array,
): Promise<boolean> {
	const value = await digest(bytes);
	try {
		return localStorage.getItem(key(projectId, coderId)) === value;
	} catch {
		return false;
	}
}

/** The coders whose files in a working copy have changes that are nowhere else. */
export async function undownloadedCoders(
	projectId: string,
	store: ProjectStore,
): Promise<string[]> {
	const out: string[] = [];
	for (const { name } of await store.list("coders")) {
		const coderId = coderOfPath(`coders/${name}`);
		if (coderId === null) continue;
		if (!(await isDownloaded(projectId, coderId, await store.read(`coders/${name}`))))
			out.push(coderId);
	}
	return out;
}
