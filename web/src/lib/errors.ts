/** What an exception says, for the user. */
export function messageOf(e: unknown): string {
	return e instanceof Error ? e.message : String(e);
}

const isNamed = (e: unknown, name: string) => e instanceof DOMException && e.name === name;

/** A file or directory that is not there. */
export const isNotFound = (e: unknown) => isNamed(e, "NotFoundError");

/** The user closed a file or folder picker without choosing. */
export const isCancelled = (e: unknown) => isNamed(e, "AbortError");
