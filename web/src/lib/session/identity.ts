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

/**
 * Takes the lock `annotation-station/<project>/<coder>` for as long as the session lives.
 * Resolves to a function that releases it, or to `null` if another tab holds it.
 */
export function lockCoder(projectId: string, coderId: string): Promise<(() => void) | null> {
	return new Promise((resolve, reject) => {
		navigator.locks
			.request(`annotation-station/${projectId}/${coderId}`, { ifAvailable: true }, (lock) => {
				if (lock === null) {
					resolve(null);
					return;
				}
				return new Promise<void>((release) => resolve(release));
			})
			.catch(reject);
	});
}
