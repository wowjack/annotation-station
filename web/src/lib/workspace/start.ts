/** Where a workspace starts that goes on from another one (web/ARCHITECTURE.md §7). */
import type { Added } from "$lib/import/added";
import type { OpenedProject } from "$lib/session/projects";

/** What takes the place of the unit area. */
export type Panel = "merge" | "compare" | "agreement" | "summary" | "codebooks" | "info";

/** A project that came in the place of the one before, and what was added to it. */
export interface Replaced {
	project: OpenedProject;
	added?: Added;
}

export interface Start {
	shown: Panel | "units";
	/** The unit one was looking at. */
	unit: string | null;
	added: Added | null;
}
