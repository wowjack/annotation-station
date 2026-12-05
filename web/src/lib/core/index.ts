/**
 * Typed wrapper over the WASM core: the only module that imports from `pkg/`.
 * See web/ARCHITECTURE.md §3.
 */
import init, { initSync, version } from "./pkg/annotation_station_wasm.js";

/** Fetch and instantiate the WASM module. Call once, before anything else. */
export async function loadCore(): Promise<void> {
	await init();
}

/** Instantiate the WASM module from its bytes (used by tests running in Node). */
export function loadCoreSync(wasm: BufferSource): void {
	initSync({ module: wasm });
}

/** The core's version string. */
export function coreVersion(): string {
	return version();
}
