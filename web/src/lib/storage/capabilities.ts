/** What this browser can do (web/ARCHITECTURE.md §4.3). */

/** Can it work in a folder in place? Otherwise projects are only kept in the browser (§10). */
export function canOpenFolders(): boolean {
	return typeof window !== "undefined" && typeof window.showDirectoryPicker === "function";
}

/**
 * Can it keep a working copy? Some versions lack the API, and private windows may refuse
 * it, which shows only when asking.
 */
export async function canKeepWorkingCopies(): Promise<boolean> {
	try {
		if (!("createWritable" in FileSystemFileHandle.prototype)) return false;
		await navigator.storage.getDirectory();
		return true;
	} catch {
		return false;
	}
}

/**
 * Does it delete a site's data after seven days without use? Safari does, and on iOS
 * every browser is built on Safari's engine.
 */
export function mayDeleteStoredData(userAgent = navigator.userAgent): boolean {
	return /AppleWebKit/.test(userAgent) && !/Chrome|Chromium|Edg\//.test(userAgent);
}
