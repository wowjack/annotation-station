/**
 * Projects from an earlier major version of the app (docs/VERSIONING.md, SPEC §3.8). Opening
 * one converts every file this app writes. Before anything is written, the files as they were
 * are kept in this browser, and the user is told once, per project and major version, what
 * changed.
 */
import { type ProjectFile, packFiles, Session } from "$lib/core";
import type { Compatibility } from "$lib/core/types/Compatibility";
import { keepOriginals, listBackups, sideBySide } from "$lib/storage/backups";
import { isCoderPath, PROJECT_FILE, UNITS_FILE } from "$lib/storage/store";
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
/** Files brought into a project are read under this, so that the core joins each one with the
 * project's own file of the same name. */
export const IMPORTED = "imported/";

/**
 * What opening these files converts, or `null` if no coder file is from an earlier major
 * version. Keeps the ones that are first. `session` has read `files`, each under its path;
 * the paths of files being brought in start with `IMPORTED`.
 *
 * A project in the browser is converted when its files are brought in, before the user is
 * told; if they went back then, what was kept tells them when they open it next.
 */
export async function prepareConversion(
	session: Session,
	projectId: string,
	files: ProjectFile[],
): Promise<Conversion | null> {
	const report = session.query({ query: "compatibility" });
	if (!report.converts) return await untold(projectId, report.current_major);
	const older = new Map(report.files.filter((f) => f.converts).map((f) => [f.name, f.version]));
	// Those coder files, by the version they are in, and what it takes to open them.
	const shared: ProjectFile[] = [];
	const byVersion = new Map<string, ProjectFile[]>();
	for (const { path: name, bytes } of files) {
		const path = name.startsWith(IMPORTED) ? name.slice(IMPORTED.length) : name;
		const version = older.get(name);
		if (!isCoderPath(path)) shared.push({ path, bytes });
		else if (version !== undefined)
			byVersion.set(version, [...(byVersion.get(version) ?? []), { path, bytes }]);
	}
	let kept = false;
	try {
		for (const [version, coders] of byVersion) {
			await keepOriginals(projectId, version, [...shared, ...coders]);
		}
		kept = true;
	} catch (e) {
		// Some private windows have no storage: the notice then offers the only copy.
		console.warn("Annotation Station: the original files could not be kept:", e);
	}
	return { report, originals: sideBySide([...shared, ...[...byVersion.values()].flat()]), kept };
}

/** The conversion of the files kept from earlier versions, if the user was not told of it. */
async function untold(projectId: string, major: number): Promise<Conversion | null> {
	if (!mustTellMajor(projectId, major)) return null;
	let backups: Awaited<ReturnType<typeof listBackups>>;
	try {
		backups = await listBackups(projectId);
	} catch {
		return null;
	}
	const originals = sideBySide((await Promise.all(backups.map((b) => b.files()))).flat());
	const get = (path: string) => originals.find((f) => f.path === path)?.bytes;
	const projectJson = get(PROJECT_FILE);
	const unitsJson = get(UNITS_FILE);
	if (!projectJson || !unitsJson) return null;
	const session = Session.open(projectJson, unitsJson);
	try {
		for (const file of originals) {
			if (isCoderPath(file.path)) session.putFile(file.path, file.bytes, now());
		}
		const report = session.query({ query: "compatibility" });
		return report.converts ? { report, originals, kept: true } : null;
	} finally {
		session.free();
	}
}

function mustTellMajor(projectId: string, major: number): boolean {
	try {
		return localStorage.getItem(key(projectId)) !== String(major);
	} catch {
		return true;
	}
}

/** Whether the user has yet to be told about this conversion in this browser. */
export function mustTell(projectId: string, conversion: Conversion | null | undefined): boolean {
	if (!conversion) return false;
	return mustTellMajor(projectId, conversion.report.current_major);
}

/** The user was told, and went on. */
export function told(projectId: string, conversion: Conversion): void {
	try {
		localStorage.setItem(key(projectId), String(conversion.report.current_major));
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
