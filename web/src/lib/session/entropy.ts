/** The things the core must not obtain itself (web/ARCHITECTURE.md §1). */

export function now(): number {
	return Date.now();
}

/** The day it is here, as `YYYY-MM-DD`. */
export function today(): string {
	const d = new Date();
	const two = (n: number) => String(n).padStart(2, "0");
	return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/** 16 random bytes from the browser's cryptographic generator. */
export function entropy(): Uint8Array {
	return crypto.getRandomValues(new Uint8Array(16));
}
