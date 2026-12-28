/**
 * What this browser remembers of who uses a project (web/ARCHITECTURE.md §5.1): the coder last
 * used, as a preselection that is never resumed silently, and which of each coder's copies of the
 * project is the one here.
 */

const lastKey = (projectId: string) => `annotation-station/identity/${projectId}`;
const copyKey = (projectId: string, coderId: string) =>
	`annotation-station/copy/${projectId}/${coderId}`;

function read(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

export function rememberedIdentity(projectId: string): string | null {
	return read(lastKey(projectId));
}

/** The number of the copy here among a coder's. Without one, it counts as another copy of theirs. */
export function rememberedCopy(projectId: string, coderId: string): number | undefined {
	const stored = read(copyKey(projectId, coderId));
	return stored !== null && /^(0|[1-9]\d{8})$/.test(stored) ? Number(stored) : undefined;
}

export function rememberIdentity(projectId: string, coderId: string, copy: number): void {
	try {
		localStorage.setItem(lastKey(projectId), coderId);
		localStorage.setItem(copyKey(projectId, coderId), String(copy));
	} catch {
		// Private windows may refuse storage. Then there is no preselection, and the copy gets a new
		// number each time, which is as good.
	}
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
