/**
 * A file that units are made from, the importer that reads it, and its options: for a new project
 * and for units that are added to one. The core checks every answer; nothing here parses the file.
 */
import { ImportJob, importers, type Options } from "$lib/core";
import type { ImporterInfo } from "$lib/core/types/ImporterInfo";
import type { ImportRecipe } from "$lib/core/types/ImportRecipe";
import { messageOf } from "$lib/errors";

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
	readonly preview: Answer<T>;

	constructor(
		/** Says what would come of an import. */
		look: Question<T>,
		/** An earlier import that this one is probably like. */
		private readonly like: ImportRecipe | null = null,
	) {
		this.preview = $derived(this.form.error ? { result: null, error: null } : this.asked(look));
	}

	private asked<R>(question: Question<R>): Answer<R> {
		if (!this.job || !this.importer) return { result: null, error: null };
		try {
			return { result: question(this.job, this.importer, this.options), error: null };
		} catch (e) {
			return { result: null, error: messageOf(e) };
		}
	}

	async chooseFile(file: File | undefined): Promise<void> {
		this.error = null;
		this.free();
		this.chooseImporter("");
		if (!file) return;
		try {
			const next = new ImportJob();
			next.addFile(file.name, new Uint8Array(await file.arrayBuffer()), file.lastModified);
			this.fileName = file.name;
			this.job = next;
			const before = this.candidates.find((i) => i.id === this.like?.importer);
			this.chooseImporter((before ?? this.candidates[0])?.id ?? "");
		} catch (e) {
			this.error = messageOf(e);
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

	/** Lets go of the file, which the core holds in memory. */
	free(): void {
		this.job?.free();
		this.job = null;
	}
}
