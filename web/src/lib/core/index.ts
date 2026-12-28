/**
 * Typed wrapper over the WASM core: the only module that imports from `pkg/`
 * (web/ARCHITECTURE.md §3). It serializes requests, parses responses into the generated
 * types, turns errors the core returns into `CoreError`, and treats any other exception
 * as fatal (§5.4): the core has trapped and must not be used again.
 */
import init, * as wasm from "./pkg/annotation_station_wasm.js";
import type { About } from "./types/About";
import type { Adding } from "./types/Adding";
import type { Addition } from "./types/Addition";
import type { Command } from "./types/Command";
import type { CommentedOn } from "./types/CommentedOn";
import type { CoreError as CoreErrorData } from "./types/CoreError";
import type { Decisions } from "./types/Decisions";
import type { DiffLine } from "./types/DiffLine";
import type { DiffWords } from "./types/DiffWords";
import type { ErrorCode } from "./types/ErrorCode";
import type { Executed } from "./types/Executed";
import type { ExportRequest } from "./types/ExportRequest";
import type { Identity } from "./types/Identity";
import type { ImporterInfo } from "./types/ImporterInfo";
import type { IncomingChoice } from "./types/IncomingChoice";
import type { MergeDetail } from "./types/MergeDetail";
import type { MergeFilter } from "./types/MergeFilter";
import type { MergeList } from "./types/MergeList";
import type { MergeOverview } from "./types/MergeOverview";
import type { OptionSpec } from "./types/OptionSpec";
import type { OptionValue } from "./types/OptionValue";
import type { Preview } from "./types/Preview";
import type { Query } from "./types/Query";
import type { QueryResult } from "./types/QueryResult";
import type { Setup } from "./types/Setup";
import type { Which } from "./types/Which";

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

/** Where two texts differ, word by word (crates/core/ARCHITECTURE.md §14). */
export function diffWords(oldText: string, newText: string): DiffWords {
	return JSON.parse(call(() => wasm.diffWords(oldText, newText)));
}

/** A file of a project, by its path (`docs/FORMATS.md`). */
export interface ProjectFile {
	path: string;
	bytes: Uint8Array;
}

/** Copies files into WASM memory for one call. */
function withFiles<T>(files: ProjectFile[], use: (given: wasm.ProjectFiles) => T): T {
	const given = new wasm.ProjectFiles();
	try {
		for (const f of files) given.add(f.path, f.bytes);
		return use(given);
	} finally {
		given.free();
	}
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

/** The files exactly as they are, as a `.zip`, without reading them. */
export function packFiles(files: ProjectFile[]): Uint8Array {
	return call(() => withFiles(files, (given) => given.zip()));
}

/** A file to download. */
export interface ExportedFile {
	name: string;
	mime: string;
	bytes: Uint8Array;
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

	/** Those of the answers given for another file that can be given for this one, too. */
	optionsLike(importer: string, answers: Options): Options {
		return JSON.parse(call(() => this.inner.optionsLike(importer, JSON.stringify(answers))));
	}

	/** What of the file is new to a project. */
	compare(session: Session, importer: string, chosen: Options): Addition {
		const options = JSON.stringify(chosen);
		return JSON.parse(call(() => this.inner.compare(session.inner, importer, options)));
	}

	/** Every file of a project with the units added to it. The session stays as it is. */
	addTo(
		session: Session,
		importer: string,
		chosen: Options,
		how: Adding,
		nowMs: number,
		entropy: Uint8Array,
	): ProjectFile[] {
		const options = JSON.stringify(chosen);
		return call(() =>
			takeFiles(
				this.inner.addTo(session.inner, importer, options, JSON.stringify(how), nowMs, entropy),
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
	/** `inner` is only for this module. */
	private constructor(readonly inner: wasm.Session) {}

	/** Opens a project from all of its files; a damaged one refuses the whole project. */
	static open(files: ProjectFile[], nowMs: number): Session {
		return new Session(call(() => withFiles(files, (given) => wasm.Session.open(given, nowMs))));
	}

	setIdentity(identity: Identity, nowMs: number, entropy: Uint8Array): string {
		return call(() => this.inner.setIdentity(JSON.stringify(identity), nowMs, entropy));
	}

	/** Which of my copies of the project this is, to be given with who I am the next time. */
	copyNumber(): number {
		return call(() => this.inner.copyNumber());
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

	/** Every file of the project, with what was done since it was opened. */
	files(): ProjectFile[] {
		return call(() => takeFiles(this.inner.files()));
	}

	/** My coder file as it is now: the only one a command changes. */
	ownFile(): ProjectFile {
		const [file] = call(() => takeFiles(this.inner.ownFile()));
		if (file === undefined) throw new Error("no identity was chosen");
		return file;
	}

	export(request: ExportRequest): ExportedFile {
		return call(() => {
			const file = this.inner.export(JSON.stringify(request));
			const out = { name: file.name(), mime: file.mime(), bytes: file.bytes() };
			file.free();
			return out;
		});
	}

	/** Compares a project file with this project, which stays as it is, to merge it. */
	incoming(zip: Uint8Array, decisions: Decisions): Incoming {
		return new Incoming(call(() => wasm.Incoming.open(this.inner, zip, JSON.stringify(decisions))));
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

/** The project that comes out of a merge, and the units that somebody's codes came in on. */
export interface Merged {
	files: ProjectFile[];
	coded: string[];
}

/** Another copy of the project on its way into mine (crates/core/ARCHITECTURE.md §8.1). */
export class Incoming {
	/** Made by `Session.incoming`. */
	constructor(private readonly inner: wasm.Incoming) {}

	overview(nowMs: number): MergeOverview {
		return JSON.parse(call(() => this.inner.overview(nowMs)));
	}

	list(filter: MergeFilter, page: number): MergeList {
		return JSON.parse(call(() => this.inner.list(JSON.stringify(filter), page)));
	}

	/** Everything about one change; `null` if there is no such change. */
	detail(about: About): MergeDetail | null {
		return JSON.parse(call(() => this.inner.detail(JSON.stringify(about))));
	}

	/** Decides the same about each of these; `null` takes decisions back. */
	decide(which: Which[], choice: IncomingChoice | null): void {
		call(() => this.inner.decide(JSON.stringify(which), JSON.stringify(choice)));
	}

	/** Says something about a unit, code or group; an empty text takes it back. */
	note(on: CommentedOn, text: string): void {
		call(() => this.inner.note(JSON.stringify(on), text));
	}

	/** What was decided so far, to open the same file again with. */
	decisions(): Decisions {
		return JSON.parse(call(() => this.inner.decisions()));
	}

	/** Refused while something still has to be decided. */
	accept(nowMs: number, entropy: Uint8Array): Merged {
		return call(() => {
			const merged = this.inner.accept(nowMs, entropy);
			try {
				return { files: takeFiles(merged.files()), coded: JSON.parse(merged.coded()) };
			} finally {
				merged.free();
			}
		});
	}

	free(): void {
		this.inner.free();
	}
}
