/**
 * The little that this browser remembers outside the project's files, in `localStorage`. Private
 * windows may refuse it: then it is as if nothing had been stored, which each use can live with.
 */
export function stored(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

/** Without a value, forgets the one there is. */
export function store(key: string, value: string | null): void {
	try {
		if (value === null) localStorage.removeItem(key);
		else localStorage.setItem(key, value);
	} catch {
		// Refused.
	}
}
