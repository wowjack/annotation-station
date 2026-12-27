/** Opening, adding, downloading and removing the projects of this browser (web/ARCHITECTURE.md §5, §10). */
import { CoreError, type ProjectFile, packFiles, Session, unpackBundle } from "$lib/core";
import { download } from "$lib/download";
import { isNotFound } from "$lib/errors";
import { PROJECT_FILE, type ProjectStore } from "$lib/storage/project-store";
import {
	askToPersist,
	createWorkingCopy,
	deleteWorkingCopy,
	hasWorkingCopy,
	type WorkingCopy,
	workingCopy,
} from "$lib/storage/working-copies";
import { recordDownloaded, wholeProject } from "./downloads";
import { now } from "./entropy";
import { lockProject, type Release } from "./lock";

/** More than any project can usefully be; a larger file is not read at all. */
const MAX_FILE_BYTES = 500 * 1024 * 1024;

/** A project opened from this browser, before anyone has said who they are. */
export interface OpenedProject {
	projectId: string;
	name: string;
	session: Session;
	store: ProjectStore;
	/** Lets go of the project, so that it can be opened again. */
	close: Release;
}

/** Runs `work` while this tab alone has the project. `work` lets go of it, unless it fails. */
async function whileLocked<T>(
	projectId: string,
	work: (release: Release) => Promise<T>,
): Promise<T> {
	const release = await lockProject(projectId);
	if (release === null)
		throw new Error(
			"This project is open in another tab of this browser. Switch to that tab, or close the project there first.",
		);
	try {
		return await work(release);
	} catch (e) {
		await release();
		throw e;
	}
}

async function open(projectId: string, release: Release): Promise<OpenedProject> {
	const store = await workingCopy(projectId).catch((e) => {
		throw isNotFound(e) ? new Error("This project is no longer in this browser.") : e;
	});
	const session = Session.open(await store.files(), now());
	let closed: Promise<void> | null = null;
	const close = () => {
		closed ??= release().finally(() => session.free());
		return closed;
	};
	return { projectId, name: session.query({ query: "project" }).name, session, store, close };
}

export function openProject(projectId: string): Promise<OpenedProject> {
	return whileLocked(projectId, (release) => open(projectId, release));
}

function projectIdOf(files: ProjectFile[]): string {
	const session = Session.open(files, now());
	try {
		return session.projectId();
	} finally {
		session.free();
	}
}

/** Keeps a project in this browser and opens it. One that is there already is never replaced. */
export async function addProject(files: ProjectFile[]): Promise<OpenedProject> {
	const projectId = projectIdOf(files);
	return whileLocked(projectId, async (release) => {
		if (await hasWorkingCopy(projectId))
			throw new Error("This project is already in this browser. Nothing was changed.");
		const store = await createWorkingCopy(projectId);
		askToPersist();
		try {
			// `project.json` goes last: without it, an interrupted copy cannot be opened.
			const last = (f: ProjectFile) => Number(f.path === PROJECT_FILE);
			for (const f of [...files].sort((a, b) => last(a) - last(b)))
				await store.write(f.path, f.bytes);
		} catch (e) {
			await deleteWorkingCopy(projectId);
			throw e;
		}
		return open(projectId, release);
	});
}

/** The files in a project file (`.zip`), all checked. */
export async function readProjectFile(file: File): Promise<ProjectFile[]> {
	if (file.size > MAX_FILE_BYTES)
		throw new Error(`${file.name} is larger than 500 MB, the most the app reads.`);
	return unpackBundle(new Uint8Array(await file.arrayBuffer()));
}

/** Opens a project file from outside this browser. */
export async function importProject(file: File): Promise<OpenedProject> {
	const files = await readProjectFile(file);
	const project = await addProject(files);
	await recordDownloaded(project.projectId, files);
	return project;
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

export async function describeProject(store: ProjectStore): Promise<ProjectDetails> {
	const session = Session.open(await store.files(), now());
	try {
		const info = session.query({ query: "project" });
		return {
			units: info.units,
			coded: info.units_coded,
			codes: info.codes,
			coders: info.coders.map((c) => ({ id: c.id, name: c.name, coded: c.units_coded })),
			created: info.created,
			changed: await store.lastSaved(),
		};
	} finally {
		session.free();
	}
}

const ZIP = "application/zip";

/** Gives the whole project, as one `.zip`, to the browser to save. */
export async function downloadProject({ projectId, store }: WorkingCopy): Promise<void> {
	const files = await store.files();
	let session: Session;
	try {
		session = Session.open(files, now());
	} catch (e) {
		if (!(e instanceof CoreError)) throw e;
		// This version cannot open it: its files as they are.
		download({ name: `${projectId}.zip`, mime: ZIP, bytes: packFiles(files) });
		return;
	}
	try {
		download(session.export(wholeProject()));
	} finally {
		session.free();
	}
	await recordDownloaded(projectId, files);
}

/** Gives the files that version 2.0 kept when it converted the project to the browser to save. */
export async function downloadOriginal(
	{ projectId }: WorkingCopy,
	{ version, store }: WorkingCopy["originals"][number],
): Promise<void> {
	const bytes = packFiles(await store.files());
	download({ name: `${projectId}-version-${version}.zip`, mime: ZIP, bytes });
}

/** Deletes a project and everything else this browser remembers of it. */
export function removeProject(projectId: string): Promise<void> {
	return whileLocked(projectId, async (release) => {
		await deleteWorkingCopy(projectId);
		for (const key of Object.keys(localStorage)) {
			const [app, , id] = key.split("/");
			if (app === "annotation-station" && id === projectId) localStorage.removeItem(key);
		}
		await release();
	});
}
