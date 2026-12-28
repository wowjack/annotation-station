/**
 * What this browser remembers of who uses a project (web/ARCHITECTURE.md §5.1): the coder last
 * used, as a preselection that is never resumed silently, and which of each coder's copies of the
 * project is the one here.
 */
import { store, stored } from "$lib/storage/local";

const lastKey = (projectId: string) => `annotation-station/identity/${projectId}`;
const copyKey = (projectId: string, coderId: string) =>
	`annotation-station/copy/${projectId}/${coderId}`;

export function rememberedIdentity(projectId: string): string | null {
	return stored(lastKey(projectId));
}

/** The number of the copy here among a coder's. Without one, it counts as another copy of theirs. */
export function rememberedCopy(projectId: string, coderId: string): number | undefined {
	const copy = stored(copyKey(projectId, coderId));
	return copy !== null && /^(0|[1-9]\d{8})$/.test(copy) ? Number(copy) : undefined;
}

/**
 * If the browser refuses to store this, there is no preselection, and the copy gets a new number
 * each time, which is as good.
 */
export function rememberIdentity(projectId: string, coderId: string, copy: number): void {
	store(lastKey(projectId), coderId);
	store(copyKey(projectId, coderId), String(copy));
}

/**
 * Forgets which copies are the ones here: for when the project is not one of them any more, but
 * what an earlier one or a file says. Whoever goes on in it does so in another copy of theirs, so
 * that nobody takes it to have what was done in the one before.
 */
export function forgetCopies(projectId: string): void {
	for (const key of Object.keys(localStorage))
		if (key.startsWith(copyKey(projectId, ""))) localStorage.removeItem(key);
}
