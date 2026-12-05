/** The two things the core must not obtain itself (web/ARCHITECTURE.md §1). */

export function now(): number {
	return Date.now();
}

/** 16 random bytes from the browser's cryptographic generator. */
export function entropy(): Uint8Array {
	return crypto.getRandomValues(new Uint8Array(16));
}
