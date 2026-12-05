/** Can this browser open a folder in place? If not, it runs in Firefox/Safari mode (M9). */
export function canOpenFolders(): boolean {
	return typeof window !== "undefined" && typeof window.showDirectoryPicker === "function";
}
