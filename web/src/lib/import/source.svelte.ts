/**
 * A file that units are made from, the importer that reads it, and its options: for a new project
 * and for units that are added to one. The core checks every answer; nothing here parses the file.
 */
import { ImportJob, importers, type Options } from "$lib/core";
import type { ImporterInfo, ImportRecipe } from "$lib/core/types";
import { messageOf } from "$lib/errors";

/** The core takes no larger one (FORMATS §1.6); checked here before the file is read. */
const MAX_FILE_BYTES = 50 * 1024 * 1024;

/** What the core answered, or why it refused. */
type Answer<T> = { result: T | null; error: string | null };

type Question<T> = (job: ImportJob, importer: string, options: Options) => T;

export class Source<T> {
	job = $state.raw<ImportJob | null>(null);
	fileName = $state("");
	error = $state<string | null>(null);
	importer = $state("");
	options = $state<Options>({});

	readonly extension = $derived(this.fileName.split(".").pop()?.toLowerCase() ?? "");
	/** The importers that read files like this one. */
	readonly candidates: ImporterInfo[] = $derived(
		this.job ? importers().filter((i) => i.accepts.includes(this.extension)) : [],
	);
	/** What the importer asks, given the answers so far. */
	readonly form = $derived(this.asked((job, importer, options) => job.options(importer, options)));
	/** What would come of the import. */
	readonly preview = $derived.by(
		(): Answer<T> => (this.form.error ? { result: null, error: null } : this.asked(this.look)),
	);

	/** Counts what was chosen, or let go of: a file that is still being read then is not wanted. */
	private choices = 0;

	constructor(
		/** Says what would come of an import. */
		private readonly look: Question<T>,
		/** An earlier import that this one is probably like. */
		private readonly like: ImportRecipe | null = null,
	) {}

	private asked<R>(question: Question<R>): Answer<R> {
		if (!this.job || !this.importer) return { result: null, error: null };
		try {
			return { result: question(this.job, this.importer, this.options), error: null };
		} catch (e) {
			return { result: null, error: messageOf(e) };
		}
	}

	async chooseFile(file: File | undefined): Promise<void> {
		this.free();
		this.error = null;
		this.fileName = "";
		this.chooseImporter("");
		if (!file) return;
		const choice = this.choices;
		try {
			if (file.size > MAX_FILE_BYTES) {
				const size = (file.size / (1024 * 1024)).toFixed(1);
				throw new Error(`${file.name} is ${size} MB; source files can be at most 50 MB`);
			}
			const bytes = new Uint8Array(await file.arrayBuffer());
			if (choice !== this.choices) return;
			this.job = new ImportJob(file.name, bytes, file.lastModified);
			this.fileName = file.name;
			const before = this.candidates.find((i) => i.id === this.like?.importer);
			this.chooseImporter((before ?? this.candidates[0])?.id ?? "");
		} catch (e) {
			if (choice === this.choices) this.error = messageOf(e);
		}
	}

	chooseImporter(id: string): void {
		this.importer = id;
		this.options =
			this.asked((job) =>
				id === this.like?.importer ? job.optionsLike(id, this.like.options) : {},
			).result ?? {};
	}

	/** Makes something of the file as it is to be read. */
	use<R>(work: Question<R>): R {
		if (!this.job) throw new Error("Choose a source file first.");
		return work(this.job, this.importer, $state.snapshot(this.options));
	}

	/** Lets go of the file, which the core holds in memory, or of one that is still being read. */
	free(): void {
		this.choices += 1;
		this.job?.free();
		this.job = null;
	}
}
