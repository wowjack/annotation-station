/** What an exception says, for the user. */
export function messageOf(e: unknown): string {
	return e instanceof Error ? e.message || e.name : String(e);
}

/** A file or directory that is not there. */
export const isNotFound = (e: unknown) => e instanceof DOMException && e.name === "NotFoundError";
