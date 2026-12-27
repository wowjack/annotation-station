/**
 * One tab per project (web/ARCHITECTURE.md §5.1): whoever has it open, changes it or removes
 * it holds its lock.
 */

/** Lets go of a project. Resolves when another tab can have it. */
export type Release = () => Promise<void>;

/** Takes a project for this tab alone; `null` if another tab has it. */
export function lockProject(projectId: string): Promise<Release | null> {
	return new Promise((resolve, reject) => {
		const released: Promise<void> = navigator.locks.request(
			`annotation-station/${projectId}`,
			{ ifAvailable: true },
			(lock) => {
				if (lock === null) {
					resolve(null);
					return;
				}
				return new Promise<void>((letGo) => {
					resolve(() => {
						letGo();
						return released;
					});
				});
			},
		);
		released.catch(reject);
	});
}
