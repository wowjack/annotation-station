/**
 * Typed wrapper over the WASM core: the only module that imports from `pkg/`
 * (web/ARCHITECTURE.md §3). It serializes requests, parses responses into the generated
 * types, turns errors the core returns into `CoreError`, and treats any other exception
 * as fatal (§5.6): the core has trapped and must not be used again.
 */
import init, * as wasm from "./pkg/annotation_station_wasm.js";
import type { CombineReport } from "./types/CombineReport";
import type { Command } from "./types/Command";
import type { CoreError as CoreErrorData } from "./types/CoreError";
import type { DiffLine } from "./types/DiffLine";
import type { ErrorCode } from "./types/ErrorCode";
import type { Executed } from "./types/Executed";
import type { ExportRequest } from "./types/ExportRequest";
import type { FileReport } from "./types/FileReport";
import type { Identity } from "./types/Identity";
import type { ImporterInfo } from "./types/ImporterInfo";
import type { OptionSpec } from "./types/OptionSpec";
import type { OptionValue } from "./types/OptionValue";
import type { Preview } from "./types/Preview";
import type { Query } from "./types/Query";
import type { QueryResult } from "./types/QueryResult";
import type { SavePlan } from "./types/SavePlan";
import type { Setup } from "./types/Setup";

/** Answers to an options form, by option key. */
export type Options = Record<string, OptionValue>;

/** Fetch and instantiate the WASM module. Call once, before anything else. */
export async function loadCore(): Promise<void> {
	await init();
}

/** Instantiate the WASM module from its bytes (used by tests running in Node). */
export function loadCoreSync(module: BufferSource): void {
	wasm.initSync({ module });
}

/** An error the core returned: a request it refused, with a stable code. */
export class CoreError extends Error {
	readonly code: ErrorCode;
	readonly detail: Record<string, string>;

	constructor(data: CoreErrorData) {
		super(data.message);
		this.name = "CoreError";
		this.code = data.code;
		this.detail = data.detail;
	}
}

/** The core trapped (a bug); its memory can no longer be trusted. */
export class CoreFatalError extends Error {
	constructor(message: string) {
		super(message);
		this.name = "CoreFatalError";
	}
}

let fatal: CoreFatalError | null = null;
const fatalListeners = new Set<(error: CoreFatalError) => void>();

/** Calls `listener` once if the core traps. Returns a function that unsubscribes. */
export function onFatal(listener: (error: CoreFatalError) => void): () => void {
	fatalListeners.add(listener);
	return () => fatalListeners.delete(listener);
}

/** The fatal error, once the core has trapped. */
export function fatalError(): CoreFatalError | null {
	return fatal;
}

/** Interprets an exception from the WASM module. */
export function classify(e: unknown): CoreError | CoreFatalError {
	if (e instanceof Error) {
		try {
			const data: unknown = JSON.parse(e.message);
			if (
				typeof data === "object" &&
				data !== null &&
				"code" in data &&
				"message" in data &&
				typeof data.code === "string" &&
				typeof data.message === "string"
			) {
				return new CoreError(data as CoreErrorData);
			}
		} catch {
			// Not JSON: not an error the core returned.
		}
	}
	return new CoreFatalError(e instanceof Error ? `${e.name}: ${e.message}` : String(e));
}

/** Runs one call into the core. After a trap, every call fails with the same error. */
export function call<T>(fn: () => T): T {
	if (fatal !== null) {
		throw fatal;
	}
	try {
		return fn();
	} catch (e) {
		const c = classify(e);
		if (c instanceof CoreFatalError) {
			fatal = c;
			console.error("Annotation Station: the core stopped:", e);
			for (const listener of fatalListeners) {
				listener(c);
			}
		}
		throw c;
	}
}

/** The core's version string. */
export function coreVersion(): string {
	return call(() => wasm.version());
}

export function importers(): ImporterInfo[] {
	return JSON.parse(call(() => wasm.importers()));
}

/** What changed from `oldText` to `newText`, line by line (crates/core/ARCHITECTURE.md §14). */
export function diffLines(oldText: string, newText: string): DiffLine[] {
	return JSON.parse(call(() => wasm.diffLines(oldText, newText)));
}

/** A file of a project, by path relative to the project folder. */
export interface ProjectFile {
	path: string;
	bytes: Uint8Array;
}

/** Copies the files out of WASM memory and frees them there. */
function takeFiles(files: wasm.ProjectFiles): ProjectFile[] {
	const out: ProjectFile[] = [];
	for (let i = 0; i < files.len(); i++) {
		out.push({ path: files.path(i), bytes: files.bytes(i) });
	}
	files.free();
	return out;
}

/** The files in a project bundle, all checked; `project.json` comes first. */
export function unpackBundle(bytes: Uint8Array): ProjectFile[] {
	return call(() => takeFiles(wasm.unpackBundle(bytes)));
}

/** Whether `project.json` `a` is in a newer version of the formats than `b`. A damaged one is
 * older than any other; one from an app newer than this one is refused, as when opened. */
export function isNewerProjectJson(a: Uint8Array, b: Uint8Array): boolean {
	return call(() => wasm.isNewerProjectJson(a, b));
}

/** The files exactly as they are, as a `.zip`, without reading them. */
export function packFiles(files: ProjectFile[]): Uint8Array {
	return call(() => {
		const pack = new wasm.FilePack();
		try {
			for (const f of files) pack.add(f.path, f.bytes);
			return pack.zip();
		} finally {
			pack.free();
		}
	});
}

/** A file to download. */
export interface ExportedFile {
	name: string;
	mime: string;
	bytes: Uint8Array;
}

/** Two copies of a project as one, or a `CoreError` with everything in the way of that. */
export function combineProjects(
	first: { name: string; bytes: Uint8Array },
	second: { name: string; bytes: Uint8Array },
): { file: ExportedFile; report: CombineReport } {
	return call(() => {
		const made = wasm.combineProjects(first.name, first.bytes, second.name, second.bytes);
		const file = made.file();
		const out = {
			file: { name: file.name(), mime: file.mime(), bytes: file.bytes() },
			report: JSON.parse(made.report()) as CombineReport,
		};
		file.free();
		made.free();
		return out;
	});
}

export class ImportJob {
	private readonly inner = call(() => new wasm.ImportJob());

	addFile(name: string, bytes: Uint8Array, modifiedMs: number): void {
		call(() => this.inner.addFile(name, bytes, modifiedMs));
	}

	options(importer: string, chosen: Options): OptionSpec[] {
		return JSON.parse(call(() => this.inner.options(importer, JSON.stringify(chosen))));
	}

	preview(importer: string, chosen: Options): Preview {
		return JSON.parse(call(() => this.inner.preview(importer, JSON.stringify(chosen))));
	}

	createProject(
		importer: string,
		chosen: Options,
		name: string,
		setup: Setup,
		nowMs: number,
		entropy: Uint8Array,
	): ProjectFile[] {
		return call(() =>
			takeFiles(
				this.inner.createProject(
					importer,
					JSON.stringify(chosen),
					name,
					JSON.stringify(setup),
					nowMs,
					entropy,
				),
			),
		);
	}

	free(): void {
		this.inner.free();
	}
}

type ResultOf<Q extends Query> = Extract<QueryResult, { query: Q["query"] }>;

/** One opened project as seen by one coder (crates/core/ARCHITECTURE.md §5). */
export class Session {
	private constructor(private readonly inner: wasm.Session) {}

	static open(projectJson: Uint8Array, unitsJson: Uint8Array): Session {
		return new Session(call(() => wasm.Session.open(projectJson, unitsJson)));
	}

	putFile(name: string, bytes: Uint8Array, nowMs: number): FileReport {
		return JSON.parse(call(() => this.inner.putFile(name, bytes, nowMs)));
	}

	fileUnreadable(name: string, why: string): void {
		call(() => this.inner.fileUnreadable(name, why));
	}

	fileGone(name: string): void {
		call(() => this.inner.fileGone(name));
	}

	setIdentity(identity: Identity, nowMs: number, entropy: Uint8Array): string {
		return call(() => this.inner.setIdentity(JSON.stringify(identity), nowMs, entropy));
	}

	execute(command: Command, nowMs: number, entropy: Uint8Array): Executed {
		return JSON.parse(call(() => this.inner.execute(JSON.stringify(command), nowMs, entropy)));
	}

	/** Sees the state through another codebook; `null`: the one I code with. */
	setViewing(codebook: string | null): void {
		call(() => this.inner.setViewing(codebook ?? ""));
	}

	query<Q extends Query>(query: Q): ResultOf<Q> {
		return JSON.parse(call(() => this.inner.query(JSON.stringify(query))));
	}

	/** The project folder's files, with everything known of each coder's work in one file. */
	projectFiles(): ProjectFile[] {
		return call(() => takeFiles(this.inner.projectFiles()));
	}

	export(request: ExportRequest): ExportedFile {
		return call(() => {
			const file = this.inner.export(JSON.stringify(request));
			const out = { name: file.name(), mime: file.mime(), bytes: file.bytes() };
			file.free();
			return out;
		});
	}

	savePlan(): SavePlan {
		return JSON.parse(call(() => this.inner.savePlan()));
	}

	ownFileBytes(): Uint8Array {
		return call(() => this.inner.ownFileBytes());
	}

	ownFileName(): string | undefined {
		return call(() => this.inner.ownFileName());
	}

	revision(): number {
		return call(() => this.inner.revision());
	}

	projectId(): string {
		return call(() => this.inner.projectId());
	}

	free(): void {
		this.inner.free();
	}
}
