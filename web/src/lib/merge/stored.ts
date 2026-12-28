/**
 * The file that a coder is merging, or merged last, with what they decided about it
 * (web/ARCHITECTURE.md §5.6). It stays in the browser until they merge another one or discard it,
 * so that a merge can be finished later, and done again after it was undone.
 */
import type { Decisions } from "$lib/core/types/Decisions";
import type { ToMerge } from "$lib/session/projects";
import { MERGES } from "$lib/storage/places";
import { Shelf } from "$lib/storage/shelf";

const ZIP = "theirs.zip";
const STATE = "merge.json";

/** What there is to say about a merge once it is finished. */
export interface Done {
	/** When the state before it was kept (`Earlier.at`). */
	kept: number;
	/** Who made the file, by name, if it says so. */
	from: string | null;
	taken: number;
	left_out: number;
	/** The units that somebody's codes came in on. */
	coded: string[];
}

export interface StoredMerge {
	/** What the file is called. */
	file: string;
	decisions: Decisions;
	/** `null` until it is finished. */
	done: Done | null;
}

const isMerge = (value: unknown): value is StoredMerge => {
	const { file, decisions, done } = (value ?? {}) as Partial<StoredMerge>;
	// The core checks the decisions.
	return (
		typeof file === "string" &&
		typeof decisions === "object" &&
		(done === null || Array.isArray(done?.coded))
	);
};

export class MergeStore {
	private readonly shelf: Shelf;

	constructor(projectId: string, coderId: string) {
		this.shelf = new Shelf(MERGES, [projectId, coderId]);
	}

	/** What is kept, without the file itself. */
	async load(): Promise<StoredMerge | null> {
		const bytes = await this.shelf.read(STATE);
		if (bytes === null) return null;
		const stored: unknown = JSON.parse(new TextDecoder().decode(bytes));
		if (!isMerge(stored)) throw new Error("What was kept of a merge cannot be read.");
		return stored;
	}

	/** The file as it was chosen. */
	async file(): Promise<Uint8Array> {
		const zip = await this.shelf.read(ZIP);
		if (zip === null) throw new Error("The file to merge is no longer in this browser.");
		return zip;
	}

	/** Keeps another file, in place of the one before and what was decided about that. */
	async begin({ name, zip }: ToMerge): Promise<StoredMerge> {
		await this.discard();
		await this.shelf.write(ZIP, zip);
		const merge = { file: name, decisions: { acts: [], notes: [] }, done: null };
		await this.save(merge);
		return merge;
	}

	async save(merge: StoredMerge): Promise<void> {
		await this.shelf.write(STATE, new TextEncoder().encode(JSON.stringify(merge)));
	}

	/** Forgets it. What is decided goes first: it is nothing without the file. */
	async discard(): Promise<void> {
		await this.shelf.remove(STATE);
		await this.shelf.remove(ZIP);
	}
}
