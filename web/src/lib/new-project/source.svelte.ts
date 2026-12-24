/**
 * What a new project is made from: the file, the importer that reads it, and its options. The
 * core checks every answer; nothing here parses the file.
 */
import { ImportJob, importers, type Options, type ProjectFile } from "$lib/core";
import type { ImporterInfo } from "$lib/core/types/ImporterInfo";
import type { Preview } from "$lib/core/types/Preview";
import type { Setup } from "$lib/core/types/Setup";
import { messageOf } from "$lib/errors";
import { entropy, now } from "$lib/session/entropy";

/** What the core answered, or why it refused. */
type Answer<T> = { result: T | null; error: string | null };

function ask<T>(question: () => T): Answer<T> {
	try {
		return { result: question(), error: null };
	} catch (e) {
		return { result: null, error: messageOf(e) };
	}
}

export class Source {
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
	readonly form = $derived(this.asked((job) => job.options(this.importer, this.options)));
	readonly preview: Answer<Preview> = $derived(
		this.form.error
			? { result: null, error: null }
			: this.asked((job) => job.preview(this.importer, this.options)),
	);

	private asked<T>(question: (job: ImportJob) => T): Answer<T> {
		const job = this.job;
		return job && this.importer ? ask(() => question(job)) : { result: null, error: null };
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
			this.importer = this.candidates[0]?.id ?? "";
		} catch (e) {
			this.error = messageOf(e);
		}
	}

	chooseImporter(id: string): void {
		this.importer = id;
		this.options = {};
	}

	/** The files of the new project. */
	files(projectName: string, setup: Setup): ProjectFile[] {
		if (!this.job) throw new Error("Choose a source file first.");
		return this.job.createProject(
			this.importer,
			$state.snapshot(this.options),
			projectName,
			setup,
			now(),
			entropy(),
		);
	}

	/** Lets go of the file, which the core holds in memory. */
	free(): void {
		this.job?.free();
		this.job = null;
	}
}
