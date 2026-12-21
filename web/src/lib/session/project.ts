/** Opening and creating project folders (ARCHITECTURE.md §4.1–§4.2). */
import { type ProjectFile, Session } from "$lib/core";
import { isCoderFile, PROJECT_FILE, type ProjectStore, UNITS_FILE } from "$lib/storage/store";
import { type Conversion, prepareConversion } from "./conversion";
import { now } from "./entropy";

/** A project read from its folder, before anyone has said who they are. */
export interface OpenedProject {
	store: ProjectStore;
	session: Session;
	projectId: string;
	name: string;
	/** Coder files that could not be brought into the copy in this browser. */
	skipped?: { name: string; why: string }[];
	/** What opening it converts from an earlier major version, if anything. */
	conversion?: Conversion | null;
}

export const NOT_A_PROJECT =
	"This folder is not an Annotation Station project: it has no project.json and data/units.json.";

/** A problem with a folder that the user can act on. */
export class FolderError extends Error {
	constructor(
		message: string,
		/** The folder already holds a project (offer to open it). */
		readonly isProject = false,
	) {
		super(message);
		this.name = "FolderError";
	}
}

function notFound(e: unknown): boolean {
	return e instanceof DOMException && e.name === "NotFoundError";
}

/**
 * Reads `project.json`, `data/units.json` and every coder file into a new session. To work in
 * it, pass `keep`: files from an earlier major version are then kept as they are before
 * anything converts them (`conversion.ts`).
 */
export async function openProject(store: ProjectStore, keep = false): Promise<OpenedProject> {
	let projectJson: Uint8Array;
	let unitsJson: Uint8Array;
	try {
		[projectJson, unitsJson] = await Promise.all([
			store.read(PROJECT_FILE),
			store.read(UNITS_FILE),
		]);
	} catch (e) {
		if (notFound(e)) {
			throw new FolderError(NOT_A_PROJECT);
		}
		throw e;
	}
	const session = Session.open(projectJson, unitsJson);
	const originals: ProjectFile[] = [
		{ path: PROJECT_FILE, bytes: projectJson },
		{ path: UNITS_FILE, bytes: unitsJson },
	];
	for (const entry of await store.list("coders")) {
		if (!isCoderFile(entry.name)) continue;
		try {
			const bytes = await store.read(`coders/${entry.name}`);
			originals.push({ path: `coders/${entry.name}`, bytes });
			session.putFile(entry.name, bytes, now());
		} catch (e) {
			session.fileUnreadable(entry.name, e instanceof Error ? e.name : "Error");
		}
	}
	const projectId = session.projectId();
	return {
		store,
		session,
		projectId,
		name: session.query({ query: "project" }).name,
		conversion: keep ? await prepareConversion(session, projectId, originals) : null,
	};
}

/** What the home screen says about a project (SPEC §3.1). */
export interface ProjectDetails {
	units: number;
	/** Units somebody has coded. */
	coded: number;
	/** Codes in the codebook. */
	codes: number;
	coders: { id: string; name: string; coded: number }[];
	created: number;
	/** When a coder file was last written here, if there is one. */
	changed: number | null;
}

/** Reads a project and lets go of it again. */
export async function describeProject(store: ProjectStore): Promise<ProjectDetails> {
	const { session } = await openProject(store);
	try {
		const info = session.query({ query: "project" });
		const written = (await store.list("coders"))
			.filter((e) => isCoderFile(e.name))
			.map((e) => e.modified);
		return {
			units: info.units,
			coded: info.units_coded,
			codes: info.codes,
			coders: info.coders.map((c) => ({ id: c.id, name: c.name, coded: c.units_coded })),
			created: info.created,
			changed: written.length > 0 ? Math.max(...written) : null,
		};
	} finally {
		session.free();
	}
}

/** Refuses a destination that already holds (part of) a project (SPEC §2.1 step 1). */
export async function checkDestination(store: ProjectStore): Promise<void> {
	const top = (await store.list("")).map((e) => e.name);
	if (top.includes(PROJECT_FILE)) {
		throw new FolderError(
			"This folder already holds a project. Open it instead, or choose an empty folder.",
			true,
		);
	}
	if ((await store.list("data")).length > 0 || (await store.list("coders")).length > 0) {
		throw new FolderError(
			"This folder already has data/ or coders/ files. Choose an empty folder.",
		);
	}
}

/** Writes a new project's files: `data/units.json` first, so that an interrupted creation never leaves an openable half. */
export async function writeNewProject(store: ProjectStore, files: ProjectFile[]): Promise<void> {
	await checkDestination(store);
	const ordered = [...files].sort(
		(a, b) => Number(a.path === PROJECT_FILE) - Number(b.path === PROJECT_FILE),
	);
	for (const file of ordered) {
		await store.write(file.path, file.bytes);
	}
}
