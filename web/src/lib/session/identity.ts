/**
 * Identity in the browser (web/ARCHITECTURE.md §5.3–§5.4): the coder last used for a
 * project in this browser (a preselection, never resumed silently), and the Web Lock
 * that keeps one coder from having the project open in two tabs.
 */

const key = (projectId: string) => `annotation-station/identity/${projectId}`;

/** The coder last chosen for this project in this browser, if any. */
export function rememberedIdentity(projectId: string): string | null {
	try {
		return localStorage.getItem(key(projectId));
	} catch {
		return null;
	}
}

export function rememberIdentity(projectId: string, coderId: string): void {
	try {
		localStorage.setItem(key(projectId), coderId);
	} catch {
		// Private windows may refuse storage; the preselection is a convenience.
	}
}

/** Resolves to a function that releases the lock, or to `null` if it is not available. */
function take(name: string, options: LockOptions): Promise<(() => void) | null> {
	return new Promise((resolve, reject) => {
		navigator.locks
			.request(name, options, (lock) => {
				if (lock === null) {
					resolve(null);
					return;
				}
				return new Promise<void>((release) => resolve(release));
			})
			.catch(reject);
	});
}

/**
 * Takes the lock `annotation-station/<project>/<coder>` for as long as the session lives.
 * Resolves to a function that releases it, or to `null` if another tab holds it.
 */
export function lockCoder(projectId: string, coderId: string): Promise<(() => void) | null> {
	return take(`annotation-station/${projectId}/${coderId}`, { ifAvailable: true });
}

/**
 * Takes a project's working copy for this tab alone, to import into it or delete it.
 * `null` if a session has it open (§10).
 */
export function lockProject(projectId: string): Promise<(() => void) | null> {
	return take(`annotation-station/${projectId}`, { ifAvailable: true });
}

/** Takes part in a project's working copy, beside other sessions; waits for an import to end. */
export function joinProject(projectId: string): Promise<(() => void) | null> {
	return take(`annotation-station/${projectId}`, { mode: "shared" });
}
