/**
 * Projects from an earlier major version of the app (docs/VERSIONING.md, SPEC §2.6). Opening
 * one converts every file this app writes. Before anything is written, the files as they were
 * are kept in this browser, and the user is told once, per project and major version, what
 * changed.
 */
import { type ProjectFile, packFiles, type Session } from "$lib/core";
import type { Compatibility } from "$lib/core/types/Compatibility";
import { keepOriginals } from "$lib/storage/backups";

export interface Conversion {
	report: Compatibility;
	/** The files from before this major version as they were read, with `project.json` and
	 * `data/units.json`: enough to open them as a project again. */
	originals: ProjectFile[];
	/** Whether `originals` are kept in this browser. */
	kept: boolean;
}

const key = (projectId: string) => `annotation-station/converted/${projectId}`;
const majorOf = (version: string) => version.split(".")[0] ?? version;

/** The major version of a file the core has read: a number before 2.0 (FORMATS §1.2). */
function majorOfFile(bytes: Uint8Array): number {
	try {
		const { version } = JSON.parse(new TextDecoder().decode(bytes)) as { version?: unknown };
		return typeof version === "string" ? Number(majorOf(version)) : 1;
	} catch {
		return 1;
	}
}

/**
 * What opening `originals`, now in `session`, converts, or `null` if nothing is older than
 * this app's major version. Keeps the originals first.
 */
export async function prepareConversion(
	session: Session,
	projectId: string,
	originals: ProjectFile[],
): Promise<Conversion | null> {
	const report = session.query({ query: "compatibility" });
	if (!report.converts) return null;
	// The files from before this major version, and what it takes to open them.
	const current = Number(majorOf(report.current));
	const older = originals.filter(
		(f) => !f.path.startsWith("coders/") || majorOfFile(f.bytes) < current,
	);
	let kept = false;
	try {
		await keepOriginals(projectId, report.oldest, older);
		kept = true;
	} catch (e) {
		// Some private windows have no storage: the notice then offers the only copy.
		console.warn("Annotation Station: the original files could not be kept:", e);
	}
	return { report, originals: older, kept };
}

/** Whether the user has yet to be told about this conversion in this browser. */
export function mustTell(projectId: string, conversion: Conversion | null | undefined): boolean {
	if (!conversion) return false;
	try {
		return localStorage.getItem(key(projectId)) !== majorOf(conversion.report.current);
	} catch {
		return true;
	}
}

/** The user was told, and went on. */
export function told(projectId: string, conversion: Conversion): void {
	try {
		localStorage.setItem(key(projectId), majorOf(conversion.report.current));
	} catch {
		// Unavailable: they are told again next time.
	}
}

/** The files as they were, as a `.zip` to download. */
export function originalsFile(
	projectName: string,
	version: string,
	files: ProjectFile[],
): { name: string; mime: string; bytes: Uint8Array } {
	const base = projectName.replace(/[^\p{L}\p{N} _-]+/gu, "").trim() || "project";
	return {
		name: `${base} (made with ${version}).zip`,
		mime: "application/zip",
		bytes: packFiles(files),
	};
}
