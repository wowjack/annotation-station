import type { SaveBlock } from "$lib/core/types/SaveBlock";
import type { SaveStatus } from "$lib/session/driver";

/** The top bar's words for each status (SPEC §3.3). */
export const STATUS_LABEL: Record<SaveStatus, string> = {
	saved: "Saved",
	saving: "Saving…",
	unsaved: "Unsaved changes",
	not_saved: "Not saved",
	blocked: "Saving blocked",
};

/** What a coder needs to know when their own file cannot be written. */
export function blockMessage(block: SaveBlock, file: string): string {
	switch (block) {
		case "own_file_invalid":
			return `Your file coders/${file} cannot be read: it may be half-written by a sync client or damaged. The app will not overwrite it, because that could destroy work. Wait for the sync to finish, or restore the file (for example from your drive's version history).`;
		case "own_file_unreadable":
			return `Your file coders/${file} could not be read. The app will not overwrite a file it cannot read. Check that the folder is available, or restore the file.`;
		case "newer_version":
			return "Your file was written by a newer version of Annotation Station. Reload the page to get the newest version before you continue.";
		case "no_identity":
			return "Choose who you are first.";
	}
}
