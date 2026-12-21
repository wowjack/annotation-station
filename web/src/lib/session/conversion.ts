/**
 * Projects from an earlier major version of the app (docs/VERSIONING.md, SPEC §3.8). Opening
 * one converts every file this app writes. Before anything is written, the files as they were
 * are kept in this browser, and the user is told once, per project and major version, what
 * changed.
 */
import { type ProjectFile, packFiles, Session } from "$lib/core";
import type { Compatibility } from "$lib/core/types/Compatibility";
import { keepOriginals, listBackups } from "$lib/storage/backups";
import { now } from "./entropy";

export interface Conversion {
	report: Compatibility;
	/** The coder files from before this major version as they were read, with `project.json`
	 * and `data/units.json`: enough to open them as a project again. */
	originals: ProjectFile[];
	/** Whether `originals` are kept in this browser. */
	kept: boolean;
}

const key = (projectId: string) => `annotation-station/converted/${projectId}`;
const majorOf = (version: string) => version.split(".")[0] ?? version;

/** The version a file is in, named as the core names it: `1.x` for a number (FORMATS §1.2).
 * `null` if it is not a file the core could have read. */
export function versionOfFile(bytes: Uint8Array): string | null {
	try {
		const { version } = JSON.parse(new TextDecoder().decode(bytes)) as { version?: unknown };
		if (typeof version === "number") return "1.x";
		if (typeof version === "string" && /^\d+\.\d+$/.test(version)) return version;
	} catch {
		// Not JSON: the core did not read it, so it is not converted either.
	}
	return null;
}

/**
 * What opening `originals`, now in `session`, converts, or `null` if nothing is older than
 * this app's major version. Keeps the originals first.
 *
 * A project in the browser is converted when its files are brought in, before the user is
 * told; if they went back then, what was kept tells them when they open it next.
 */
export async function prepareConversion(
	session: Session,
	projectId: string,
	originals: ProjectFile[],
): Promise<Conversion | null> {
	const report = session.query({ query: "compatibility" });
	if (!report.converts) return await untold(projectId, majorOf(report.current));
	// The coder files from before this major version, by the version they are in, and what
	// it takes to open them.
	const current = Number(majorOf(report.current));
	const shared = originals.filter((f) => !f.path.startsWith("coders/"));
	const byVersion = new Map<string, ProjectFile[]>();
	for (const file of originals) {
		const version = file.path.startsWith("coders/") ? versionOfFile(file.bytes) : null;
		if (version === null || Number(majorOf(version)) >= current) continue;
		byVersion.set(version, [...(byVersion.get(version) ?? []), file]);
	}
	let kept = false;
	try {
		for (const [version, files] of byVersion) {
			await keepOriginals(projectId, version, [...shared, ...files]);
		}
		kept = true;
	} catch (e) {
		// Some private windows have no storage: the notice then offers the only copy.
		console.warn("Annotation Station: the original files could not be kept:", e);
	}
	return { report, originals: [...shared, ...[...byVersion.values()].flat()], kept };
}

/** The conversion of the files kept from earlier versions, if the user was not told of it. */
async function untold(projectId: string, current: string): Promise<Conversion | null> {
	if (!mustTellMajor(projectId, current)) return null;
	let backups: Awaited<ReturnType<typeof listBackups>>;
	try {
		backups = await listBackups(projectId);
	} catch {
		return null;
	}
	const originals: ProjectFile[] = [];
	for (const backup of backups) {
		for (const file of await backup.files()) {
			if (!originals.some((f) => f.path === file.path)) originals.push(file);
			else if (file.path.startsWith("coders/"))
				// The same coder's file from another version: a copy the core joins with it.
				originals.push({
					...file,
					path: file.path.replace(/\.json$/, ` (from ${backup.version}).json`),
				});
		}
	}
	const get = (path: string) => originals.find((f) => f.path === path)?.bytes;
	const projectJson = get("project.json");
	const unitsJson = get("data/units.json");
	if (!projectJson || !unitsJson) return null;
	const session = Session.open(projectJson, unitsJson);
	try {
		for (const file of originals) {
			if (file.path.startsWith("coders/")) session.putFile(file.path.slice(7), file.bytes, now());
		}
		const report = session.query({ query: "compatibility" });
		return report.converts ? { report, originals, kept: true } : null;
	} finally {
		session.free();
	}
}

function mustTellMajor(projectId: string, major: string): boolean {
	try {
		return localStorage.getItem(key(projectId)) !== major;
	} catch {
		return true;
	}
}

/** Whether the user has yet to be told about this conversion in this browser. */
export function mustTell(projectId: string, conversion: Conversion | null | undefined): boolean {
	if (!conversion) return false;
	return mustTellMajor(projectId, majorOf(conversion.report.current));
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
