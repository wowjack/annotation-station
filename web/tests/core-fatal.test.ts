// A core panic poisons the WASM instance, so this file has a module of its own.
import { beforeAll, expect, it, vi } from "vitest";
import {
	CoreFatalError,
	call,
	coreVersion,
	fatalError,
	ImportJob,
	onFatal,
	Session,
} from "$lib/core";
import * as pkg from "$lib/core/pkg/annotation_station_wasm.js";
import { newProject, T, withCoder } from "./browser";
import { bytes, loadCore } from "./wasm";

beforeAll(loadCore);

it("treats a core panic as fatal: logged, reported once, and every later call fails", async () => {
	const logged = vi.spyOn(console, "error").mockImplementation(() => {});
	const reported: CoreFatalError[] = [];
	const unsubscribed = vi.fn();
	onFatal(unsubscribed)();
	// One listener that fails keeps nobody else from hearing of it.
	onFatal(() => {
		throw new Error("a listener that fails");
	});
	onFatal((e) => reported.push(e));
	expect(coreVersion()).toBeTruthy();

	const files = newProject();
	const session = Session.open(files, T);
	const job = new ImportJob("a.csv", bytes("text\none\n"), T);
	const { id, zip } = withCoder(files, "Bo", 40);
	session.setIdentity({ kind: "new", name: "Ana" }, T, new Uint8Array(16));
	expect(id).not.toBe(session.query({ query: "project" }).coders[0]?.id);
	const incoming = session.incoming(new Uint8Array(await zip.arrayBuffer()), {
		acts: [],
		notes: [],
	});

	expect(() => call(() => pkg.panicForTest())).toThrow(CoreFatalError);
	expect(unsubscribed).not.toHaveBeenCalled();
	expect(reported).toHaveLength(1);
	expect(fatalError()).toBe(reported[0]);
	// The panic hook wrote the panic's message before the trap.
	expect(logged.mock.calls.flat().join(" ")).toContain("panic requested by a test");

	expect(() => coreVersion()).toThrow(reported[0]);
	expect(reported).toHaveLength(1);

	// The screens let go of what they hold when they go away. That does not reach the core any more.
	const freed = [pkg.Session, pkg.ImportJob, pkg.Incoming].map((made) =>
		vi.spyOn(made.prototype, "free"),
	);
	for (const held of [incoming, job, session]) held.free();
	for (const free of freed) expect(free).not.toHaveBeenCalled();

	// Whoever asks to be told only now has to know, too.
	const late = vi.fn();
	onFatal(late);
	expect(late).toHaveBeenCalledExactlyOnceWith(reported[0]);
	logged.mockRestore();
});
