/**
 * The coder last used for a project in this browser (web/ARCHITECTURE.md §5.1): a
 * preselection, never resumed silently.
 */

const key = (projectId: string) => `annotation-station/identity/${projectId}`;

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
