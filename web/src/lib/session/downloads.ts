/**
 * Whether a coder's work exists outside this browser (web/ARCHITECTURE.md §10): a SHA-256
 * of their file as last downloaded, or as it was in the project file it came with. Only the
 * digest is kept, in `localStorage`.
 */
import type { ProjectFile } from "$lib/core";
import type { ExportRequest } from "$lib/core/types/ExportRequest";
import { coderOfPath } from "$lib/storage/project-store";
import { now, today } from "./entropy";

/** The whole project in one file, made now. */
export const wholeProject = (): ExportRequest => ({
	export: "bundle",
	exported_ms: now(),
	date: today(),
});

const key = (projectId: string, coderId: string) =>
	`annotation-station/downloaded/${projectId}/${coderId}`;

async function digest(bytes: Uint8Array): Promise<string> {
	const hash = await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>);
	return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** The coder files among these are now outside this browser. */
export async function recordDownloaded(projectId: string, files: ProjectFile[]): Promise<void> {
	for (const { path, bytes } of files) {
		const coderId = coderOfPath(path);
		if (coderId === null) continue;
		const value = await digest(bytes);
		try {
			localStorage.setItem(key(projectId, coderId), value);
		} catch {
			// Storage refused: the app keeps asking to download, which is the safe side.
		}
	}
}

/**
 * What a coder did is only in this browser until it is downloaded again, whatever their file says:
 * for units that they add, which are files of their own.
 */
export function forgetDownloaded(projectId: string, coderId: string): void {
	localStorage.removeItem(key(projectId, coderId));
}

/** The coders among whose files are changes that are nowhere else. */
export async function undownloadedCoders(
	projectId: string,
	files: ProjectFile[],
): Promise<string[]> {
	const out: string[] = [];
	for (const { path, bytes } of files) {
		const coderId = coderOfPath(path);
		if (coderId === null) continue;
		const value = await digest(bytes);
		let recorded: string | null = null;
		try {
			recorded = localStorage.getItem(key(projectId, coderId));
		} catch {
			// Unknown counts as not downloaded.
		}
		if (recorded !== value) out.push(coderId);
	}
	return out;
}
