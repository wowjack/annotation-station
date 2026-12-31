/**
 * Earlier states of a project (SPEC §3.10): all of its files as they were before a merge, before
 * units were added, and before going back to one of these states. Each is a `.zip` and a note of
 * what followed.
 */
import { type ProjectFile, packFiles, unpackBundle } from "$lib/core";
import { EARLIER } from "$lib/storage/places";
import { Shelf } from "$lib/storage/shelf";
import { now } from "./entropy";

const KEPT = 10;

/** What replaces a project: a file that is merged or that units are added from, or going back. */
export type Step = { what: "merge" | "add"; file: string } | { what: "return"; to: number };
/** What was done after a state was kept, and the name of who did it. */
export type Followed = Step & { by: string };

export interface Earlier {
	/** When it was kept. No two are the same, and a later one has a later time. */
	at: number;
	/** `null` if that cannot be read any more. */
	followed: Followed | null;
}

const shelfOf = (projectId: string) => new Shelf(EARLIER, [projectId]);

/** When the states were kept, the latest first. */
async function times(shelf: Shelf): Promise<number[]> {
	const found = (await shelf.names()).map((name) => /^(\d+)\.zip$/.exec(name)?.[1]);
	return found.flatMap((at) => (at === undefined ? [] : [Number(at)])).sort((a, b) => b - a);
}

function read(note: Uint8Array | null): Followed | null {
	if (note === null) return null;
	try {
		const { what, by, file, to } = JSON.parse(new TextDecoder().decode(note));
		if (typeof by !== "string") return null;
		if ((what === "merge" || what === "add") && typeof file === "string") return { what, by, file };
		if (what === "return" && typeof to === "number") return { what, by, to };
	} catch {
		// Damaged: the state itself is still there.
	}
	return null;
}

/** Keeps a state, and no more than the last ten. Resolves to its `at`. */
export async function keepEarlier(
	projectId: string,
	files: ProjectFile[],
	followed: Followed,
): Promise<number> {
	const shelf = shelfOf(projectId);
	const kept = await times(shelf);
	const at = Math.max(now(), (kept[0] ?? 0) + 1);
	const zip = packFiles(files);
	try {
		await shelf.write(`${at}.json`, new TextEncoder().encode(JSON.stringify(followed)));
		await shelf.write(`${at}.zip`, zip);
	} catch (e) {
		// A note without its state would stay for good. That it could not be kept matters more.
		await dropEarlier(projectId, at).catch(() => {});
		throw e;
	}
	for (const old of kept.slice(KEPT - 1)) await dropEarlier(projectId, old);
	return at;
}

export async function dropEarlier(projectId: string, at: number): Promise<void> {
	const shelf = shelfOf(projectId);
	await shelf.remove(`${at}.zip`);
	await shelf.remove(`${at}.json`);
}

/** The states there are, the latest first. */
export async function listEarlier(projectId: string): Promise<Earlier[]> {
	const shelf = shelfOf(projectId);
	const out: Earlier[] = [];
	for (const at of await times(shelf))
		out.push({ at, followed: read(await shelf.read(`${at}.json`)) });
	return out;
}

/** The files of a project as they were. */
export async function readEarlier(projectId: string, at: number): Promise<ProjectFile[]> {
	const zip = await shelfOf(projectId).read(`${at}.zip`);
	if (zip === null) throw new Error("This state of the project is no longer in this browser.");
	return unpackBundle(zip);
}
