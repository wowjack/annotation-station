import { readFileSync } from "node:fs";
import { loadCoreSync } from "$lib/core";

/** Instantiates the real WASM core (built by `just test`) for a test file. */
export function loadCore(): void {
	loadCoreSync(
		readFileSync(new URL("../src/lib/core/pkg/annotation_station_wasm_bg.wasm", import.meta.url)),
	);
}

export const bytes = (s: string): Uint8Array => new TextEncoder().encode(s);
export const text = (b: Uint8Array): string => new TextDecoder().decode(b);
export const entropy = (n = 1): Uint8Array => new Uint8Array(16).fill(n);
