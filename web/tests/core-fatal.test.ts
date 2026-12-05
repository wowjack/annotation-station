// A core panic poisons the WASM instance, so this file has a module of its own.
import { beforeAll, expect, it, vi } from "vitest";
import { CoreFatalError, call, coreVersion, fatalError, onFatal } from "$lib/core";
import { panicForTest } from "$lib/core/pkg/annotation_station_wasm.js";
import { loadCore } from "./wasm";

beforeAll(loadCore);

it("treats a core panic as fatal: logged, reported once, and every later call fails", () => {
	const logged = vi.spyOn(console, "error").mockImplementation(() => {});
	const reported: CoreFatalError[] = [];
	onFatal((e) => reported.push(e));
	expect(coreVersion()).toBeTruthy();

	expect(() => call(() => panicForTest())).toThrow(CoreFatalError);
	expect(reported).toHaveLength(1);
	expect(fatalError()).toBe(reported[0]);
	// The panic hook wrote the panic's message before the trap.
	expect(logged.mock.calls.flat().join(" ")).toContain("panic requested by a test");

	expect(() => coreVersion()).toThrow(reported[0]);
	expect(reported).toHaveLength(1);
	logged.mockRestore();
});
