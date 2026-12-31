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

/** Forgets everything that is stored under such a key. Returns what stores it again. */
export function forgetAll(such: (key: string) => boolean): () => void {
	const forgotten: [string, string][] = [];
	try {
		for (const key of Object.keys(localStorage).filter(such)) {
			forgotten.push([key, localStorage.getItem(key) ?? ""]);
			localStorage.removeItem(key);
		}
	} catch {
		// Refused: there is nothing to forget.
	}
	return () => {
		for (const [key, value] of forgotten) store(key, value);
	};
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
