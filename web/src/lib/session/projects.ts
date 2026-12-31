/** Opening, adding, downloading and removing the projects of this browser (web/ARCHITECTURE.md §5, §10). */
import { CoreError, type ProjectFile, packFiles, Session, unpackBundle } from "$lib/core";
import { download } from "$lib/download";
import { messageOf } from "$lib/errors";
import { forgetAll } from "$lib/storage/local";
import { PENDING } from "$lib/storage/places";
import { PROJECT_FILE, type ProjectStore } from "$lib/storage/project-store";
import { Shelf } from "$lib/storage/shelf";
import {
	askToPersist,
	createWorkingCopy,
	deleteWorkingCopy,
	hasWorkingCopy,
	replaceFiles,
	type WorkingCopy,
	workingCopy,
} from "$lib/storage/working-copies";
import { recordDownloaded, undownloadedCoders, wholeProject } from "./downloads";
import { now } from "./entropy";
import { forgetCopies } from "./identity";
import { lockProject, type Release } from "./lock";

/** More than any project can usefully be; a larger file is not read at all. */
const MAX_FILE_BYTES = 500 * 1024 * 1024;

/** A project opened from this browser, before anyone has said who they are. */
export interface OpenedProject {
	projectId: string;
	name: string;
	session: Session;
	store: ProjectStore;
	/**
	 * Puts these files in the place of all of its files, completely or not at all, and opens the
	 * project again (§5.5). This one is over then. Before that, nothing may be written any more. If
	 * it fails with anything but `ReplacedLater`, nothing has changed.
	 */
	replace: (files: ProjectFile[]) => Promise<OpenedProject>;
	/** Lets go of the project, so that it can be opened again. */
	close: Release;
}

/**
 * The files of a project will be replaced once it is opened again; until then it is closed. That is
 * so whatever the cause is, also if the core stopped: it matters to whoever would undo something.
 */
export class ReplacedLater extends Error {
	constructor(cause: unknown) {
		const reason = messageOf(cause).replace(/\.$/, "");
		super(
			`The project could not be written (${reason}). Nothing is lost: it is finished when you open the project again.`,
			{ cause },
		);
		this.name = "ReplacedLater";
	}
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

/** Where the files are that are to replace a project's: all of them in one. */
const pendingOf = (projectId: string) => new Shelf(PENDING, [projectId]);
const PENDING_FILE = "project.zip";

/** Goes on with replacing the files of a project, if that was begun. */
async function replacePending(projectId: string): Promise<void> {
	const pending = pendingOf(projectId);
	const zip = await pending.read(PENDING_FILE);
	if (zip === null) return;
	await replaceFiles(projectId, unpackBundle(zip));
	// Before anybody works in the project: from now on, what is there is newer.
	await pending.remove(PENDING_FILE);
}

/** The files of a project. While they are being replaced (§5.5), they are the new ones. */
async function filesOf({ projectId, store }: WorkingCopy): Promise<ProjectFile[]> {
	const zip = await pendingOf(projectId).read(PENDING_FILE);
	return zip === null ? store.files() : unpackBundle(zip);
}

async function open(projectId: string, release: Release): Promise<OpenedProject> {
	const store = await workingCopy(projectId);
	await replacePending(projectId);
	const session = Session.open(await store.files(), now());
	let name: string;
	try {
		({ name } = session.query({ query: "project" }));
	} catch (e) {
		session.free();
		throw e;
	}
	/** Whether other files take the place of these, once that is known, while they are written. */
	let replaced: Promise<boolean> | null = null;
	/** Resolves when this one is over. */
	let over: Promise<void> | null = null;
	const close = () => {
		over ??= (async () => {
			// If so, the project is for whoever replaced them to close.
			if (await replaced) return;
			await release().finally(() => session.free());
		})();
		return over;
	};
	const replace = async (files: ProjectFile[]) => {
		if (over !== null || replaced !== null) throw new Error("This project is not open any more.");
		const written = pendingOf(projectId).write(PENDING_FILE, packFiles(files));
		replaced = written.then(
			() => true,
			() => false,
		);
		try {
			await written;
		} catch (e) {
			replaced = null;
			throw e;
		}
		// From here on, these are the project.
		over ??= Promise.resolve();
		session.free();
		try {
			return await open(projectId, release);
		} catch (e) {
			await release();
			throw new ReplacedLater(e);
		}
	};
	return { projectId, name, session, store, replace, close };
}

export function openProject(projectId: string): Promise<OpenedProject> {
	return whileLocked(projectId, (release) => open(projectId, release));
}

/** Opens the project that these files are, only for `work`. */
function peek<T>(files: ProjectFile[], work: (session: Session) => T): T {
	const session = Session.open(files, now());
	try {
		return work(session);
	} finally {
		session.free();
	}
}

/** Which project these files are. All of them are checked. */
const idOf = (files: ProjectFile[]) => peek(files, (session) => session.projectId());

/** Keeps a project in this browser and opens it. One that is there already is never replaced. */
export async function addProject(files: ProjectFile[]): Promise<OpenedProject> {
	const projectId = idOf(files);
	return whileLocked(projectId, async (release) => {
		if (await hasWorkingCopy(projectId))
			throw new Error("This project is already in this browser. Nothing was changed.");
		return add(projectId, files, release);
	});
}

/** The same for a project that this tab has and that is not there. */
async function add(
	projectId: string,
	files: ProjectFile[],
	release: Release,
): Promise<OpenedProject> {
	const store = await createWorkingCopy(projectId);
	forgetCopies(projectId);
	askToPersist();
	try {
		// `project.json` goes last: without it, an interrupted copy cannot be opened.
		const last = (f: ProjectFile) => Number(f.path === PROJECT_FILE);
		for (const f of [...files].sort((a, b) => last(a) - last(b)))
			await store.write(f.path, f.bytes);
	} catch (e) {
		// What cannot be deleted either is an interrupted copy. Why there is one matters more.
		await deleteWorkingCopy(projectId).catch(() => {});
		throw e;
	}
	return open(projectId, release);
}

/** A project file, to be merged into a project that is open. */
export interface ToMerge {
	name: string;
	zip: Uint8Array;
}

/** Reads a project file whole, without looking into it. */
export async function readFile(file: File): Promise<ToMerge> {
	if (file.size > MAX_FILE_BYTES)
		throw new Error(`${file.name} is larger than 500 MB, the most the app reads.`);
	return { name: file.name, zip: new Uint8Array(await file.arrayBuffer()) };
}

/**
 * Opens a project file from outside this browser. If its project is here already, that is opened,
 * and the file is to be merged into it.
 */
export async function importProject(
	file: File,
): Promise<{ project: OpenedProject; merge: ToMerge | null }> {
	const read = await readFile(file);
	const files = unpackBundle(read.zip);
	const projectId = idOf(files);
	return whileLocked(projectId, async (release) => {
		if (await hasWorkingCopy(projectId))
			return { project: await open(projectId, release), merge: read };
		const project = await add(projectId, files, release);
		try {
			await recordDownloaded(projectId, files);
		} catch (e) {
			await project.close();
			throw e;
		}
		return { project, merge: null };
	});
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

export async function describeProject(copy: WorkingCopy): Promise<ProjectDetails> {
	const info = peek(await filesOf(copy), (session) => session.query({ query: "project" }));
	return {
		units: info.units,
		coded: info.units_coded,
		codes: info.codes,
		coders: info.coders.map((c) => ({ id: c.id, name: c.name, coded: c.units_coded })),
		created: info.created,
		changed: await copy.store.lastSaved(),
	};
}

const ZIP = "application/zip";

/** The coders whose work in a project has changes that are nowhere else. */
export async function undownloadedIn(copy: WorkingCopy): Promise<string[]> {
	const files = await filesOf(copy).catch((e) => {
		if (!(e instanceof CoreError)) throw e;
		return copy.store.files();
	});
	return undownloadedCoders(copy.projectId, files);
}

/** Gives the whole project, as one `.zip`, to the browser to save. */
export async function downloadProject(copy: WorkingCopy): Promise<void> {
	const { projectId, store } = copy;
	try {
		const files = await filesOf(copy);
		download(peek(files, (session) => session.export(wholeProject())));
		await recordDownloaded(projectId, files);
	} catch (e) {
		if (!(e instanceof CoreError)) throw e;
		// This version cannot open it: its files as they are.
		const pending = await pendingOf(projectId).read(PENDING_FILE);
		const bytes = pending ?? packFiles(await store.files());
		download({ name: `${projectId}.zip`, mime: ZIP, bytes });
	}
}

/** Deletes a project and everything else this browser remembers of it. */
export function removeProject(projectId: string): Promise<void> {
	return whileLocked(projectId, async (release) => {
		await deleteWorkingCopy(projectId);
		forgetAll((key) => {
			const [app, , id] = key.split("/");
			return app === "annotation-station" && id === projectId;
		});
		await release();
	});
}
