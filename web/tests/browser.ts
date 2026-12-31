/** What the app gets from the browser, for tests of the projects kept in it. */
import { resolveObjectURL } from "node:buffer";
import { vi } from "vitest";
import { ImportJob, type ProjectFile, Session } from "$lib/core";
import type { Command } from "$lib/core/types";
import { wholeProject } from "$lib/session/downloads";
import { FakeDir } from "./fake-fs";
import { bytes, entropy, text } from "./wasm";

export const T = 1_800_000_000_000;

/**
 * Web Locks as far as the app uses them: exclusive, if available. As in browsers, the answer comes
 * later, never while `request` is being called.
 */
function fakeLocks() {
	const held = new Set<string>();
	return {
		async request(
			name: string,
			options: LockOptions,
			run: (lock: { name: string } | null) => Promise<void> | undefined,
		) {
			if (!options.ifAvailable) throw new Error("the fake locks do not wait");
			await Promise.resolve();
			if (held.has(name)) return run(null);
			held.add(name);
			try {
				await run({ name });
			} finally {
				held.delete(name);
			}
		},
	};
}

/** `localStorage`: entries are the object's own properties and always text; methods are not. */
function fakeLocalStorage(): Storage {
	const methods = {
		getItem(this: object, key: string) {
			return Object.hasOwn(this, key) ? (this as Record<string, string>)[key] : null;
		},
		setItem(this: Record<string, string>, key: string, value: unknown) {
			this[String(key)] = String(value);
		},
		removeItem(this: Record<string, string>, key: string) {
			delete this[key];
		},
		clear(this: Record<string, string>) {
			for (const key of Object.keys(this)) delete this[key];
		},
		key(this: object, index: number) {
			return Object.keys(this)[index] ?? null;
		},
	};
	Object.defineProperty(methods, "length", {
		get(this: object) {
			return Object.keys(this).length;
		},
	});
	return Object.create(methods) as Storage;
}

/** From now on the browser refuses `localStorage`, whatever is done with it. */
export function refuseLocalStorage(): void {
	const refuse = () => {
		throw new DOMException("The operation is insecure.", "SecurityError");
	};
	vi.stubGlobal(
		"localStorage",
		new Proxy({}, { get: refuse, set: refuse, ownKeys: refuse, deleteProperty: refuse }),
	);
}

/** What was handed to the browser to save, the oldest first. */
export const saved: { name: string; blob: Blob; address: string }[] = [];

/** A link as far as `download.ts` uses it, which saves what it leads to. */
function fakeLink(tag: string) {
	if (tag !== "a") throw new Error("the fake page makes only links");
	const link = {
		href: "",
		download: "",
		click() {
			const blob = resolveObjectURL(link.href);
			if (!blob) throw new Error(`${link.href} leads nowhere`);
			saved.push({ name: link.download, blob: blob as Blob, address: link.href });
		},
	};
	return link;
}

/** Tells the page something. Returns whether it was fine with it. */
export function tell(target: "window" | "document", type: string): boolean {
	return (target === "window" ? window : document).dispatchEvent(
		new Event(type, { cancelable: true }),
	);
}

/** Starts the browser with these files in it. Whatever was open before is not any more. */
export function startBrowser(opfs = new FakeDir()): FakeDir {
	saved.length = 0;
	opfs.clock.endsAfter = Number.POSITIVE_INFINITY;
	vi.stubGlobal("navigator", {
		storage: { getDirectory: async () => opfs.asHandle(), persist: async () => true },
		locks: fakeLocks(),
	});
	vi.stubGlobal("window", new EventTarget());
	const page = { visibilityState: "visible", createElement: fakeLink };
	vi.stubGlobal("document", Object.assign(new EventTarget(), page));
	return opfs;
}

/** A browser that nothing was done in yet. Returns its files. */
export function newBrowser(): FakeDir {
	vi.stubGlobal("localStorage", fakeLocalStorage());
	return startBrowser();
}

/** A new project's files. */
export function newProject(csv = "text\none\ntwo\n"): ProjectFile[] {
	const job = new ImportJob("a.csv", bytes(csv), 1);
	const setup = job.preview("long-table", {}).default_setup;
	const files = job.createProject("long-table", {}, "Study", setup, T, entropy(9));
	job.free();
	return files;
}

/** The project after someone joined it and did this, their id, and it as a `.zip`. */
export function withCoder(
	files: ProjectFile[],
	name: string,
	seed: number,
	commands: Command[] = [{ command: "create_node", kind: "code", name: "Hope" }],
) {
	const s = Session.open(files, T);
	const id = s.setIdentity({ kind: "new", name }, T, entropy(seed));
	for (const [i, command] of commands.entries()) s.execute(command, T + 1, entropy(seed + 1 + i));
	const { name: zipName, bytes: zip } = s.export(wholeProject());
	const result = { id, files: s.files(), zip: new File([zip as BlobPart], zipName) };
	s.free();
	return result;
}

export const show = (files: ProjectFile[]) => files.map((f) => [f.path, text(f.bytes)]);
