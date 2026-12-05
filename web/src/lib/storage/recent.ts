/**
 * Recently opened project folders (web/ARCHITECTURE.md §4.3), kept in IndexedDB because
 * directory handles can be stored there. No study data is stored: only the project's
 * id and name, the handle and when it was last opened.
 */

export interface RecentProject {
	projectId: string;
	name: string;
	handle: FileSystemDirectoryHandle;
	lastOpened: number;
}

const DB = "annotation-station";
const STORE = "recent-projects";

function database(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(DB, 1);
		request.onupgradeneeded = () =>
			request.result.createObjectStore(STORE, { keyPath: "projectId" });
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
	});
}

async function transact<T>(
	mode: IDBTransactionMode,
	run: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
	const db = await database();
	try {
		return await new Promise<T>((resolve, reject) => {
			const request = run(db.transaction(STORE, mode).objectStore(STORE));
			request.onsuccess = () => resolve(request.result);
			request.onerror = () => reject(request.error);
		});
	} finally {
		db.close();
	}
}

/** Most recent first. */
export async function listRecent(): Promise<RecentProject[]> {
	const all = await transact<RecentProject[]>("readonly", (s) => s.getAll());
	return all.sort((a, b) => b.lastOpened - a.lastOpened);
}

export async function rememberRecent(project: RecentProject): Promise<void> {
	await transact("readwrite", (s) => s.put(project));
}

export async function forgetRecent(projectId: string): Promise<void> {
	await transact("readwrite", (s) => s.delete(projectId));
}

/**
 * Whether the app may read and write the folder. With `ask`, asks the user if the
 * browser needs to (which must happen during a click).
 */
export async function hasPermission(
	handle: FileSystemDirectoryHandle,
	ask: boolean,
): Promise<boolean> {
	const options = { mode: "readwrite" } as const;
	if ((await handle.queryPermission(options)) === "granted") {
		return true;
	}
	return ask && (await handle.requestPermission(options)) === "granted";
}
