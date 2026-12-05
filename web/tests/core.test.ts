import { readFileSync } from "node:fs";
import { beforeAll, expect, it } from "vitest";
import { coreVersion, loadCoreSync } from "$lib/core";

beforeAll(() => {
	loadCoreSync(
		readFileSync(new URL("../src/lib/core/pkg/annotation_station_wasm_bg.wasm", import.meta.url)),
	);
});

it("reports the Cargo workspace version through WASM", () => {
	const cargo = readFileSync(new URL("../../Cargo.toml", import.meta.url), "utf8");
	const expected = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(cargo)?.[1];
	expect(expected).toBeDefined();
	expect(coreVersion()).toBe(expected);
});
