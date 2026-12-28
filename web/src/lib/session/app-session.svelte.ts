/**
 * The reactive session the screens use (web/ARCHITECTURE.md §6.1): a core session, what
 * saves it, and the state the UI shows. Components read through `query`, which re-runs
 * whenever `revision` changes.
 */
import type { ProjectFile } from "$lib/core";
import type { Command } from "$lib/core/types/Command";
import type { Executed } from "$lib/core/types/Executed";
import type { ExportRequest } from "$lib/core/types/ExportRequest";
import type { Identity } from "$lib/core/types/Identity";
import type { Query } from "$lib/core/types/Query";
import type { QueryResult } from "$lib/core/types/QueryResult";
import { download } from "$lib/download";
import { forgetDownloaded, recordDownloaded, undownloadedCoders, wholeProject } from "./downloads";
import { dropEarlier, keepEarlier, readEarlier, type Step } from "./earlier";
import { entropy, now } from "./entropy";
import { forgetCopies, rememberedCopy, rememberIdentity } from "./identity";
import { type OpenedProject, ReplacedLater } from "./projects";
import { Saver, type SaveState } from "./saver";

export class AppSession {
	revision = $state(0);
	save = $state<SaveState>({ status: "saved", error: null });
	/** My work has changes that are only in this browser (§10). */
	undownloaded = $state(false);
	/** The codebook the state is seen through, if not the one I code with. */
	viewing = $state<string | null>(null);

	private readonly saver: Saver;
	/** Mine first, then whatever else is saved like my work. */
	private readonly savers: Saver[] = [];
	/** Ends when the project is closed. */
	private readonly ended = new AbortController();
	/** How often I have changed the project since it was opened. */
	changes = 0;
	/** Nothing may change while other files are put in the place of the project's. */
	private replacing = false;

	private constructor(
		readonly project: OpenedProject,
		readonly coderId: string,
	) {
		this.revision = project.session.revision();
		// All of the project that is ever written while it is open: my own file.
		this.saver = this.saves(
			async () => {
				const mine = project.session.ownFile();
				await project.store.write(mine.path, mine.bytes);
			},
			(state) => {
				this.save = state;
			},
		);
	}

	/** Has something saved whenever my work is: after it changed, and before the project closes. */
	saves(write: () => Promise<void>, onChange: (state: SaveState) => void): Saver {
		const saver = new Saver(write, onChange);
		this.savers.push(saver);
		return saver;
	}

	/** Says who "I" am in a project, for as long as it is open. */
	static async begin(project: OpenedProject, who: Identity): Promise<AppSession> {
		const me =
			who.kind === "existing"
				? { ...who, copy: rememberedCopy(project.projectId, who.coder) }
				: who;
		const coderId = project.session.setIdentity(me, now(), entropy());
		rememberIdentity(project.projectId, coderId, project.session.copyNumber());
		const app = new AppSession(project, coderId);
		if (who.kind === "new") {
			app.changed();
			await app.flush();
		} else {
			const mine = [project.session.ownFile()];
			app.undownloaded = (await undownloadedCoders(project.projectId, mine)).length > 0;
		}
		app.saveBeforeLeaving();
		return app;
	}

	private changed(): void {
		this.changes += 1;
		this.revision = this.project.session.revision();
		this.undownloaded = true;
		this.saver.changed();
	}

	private saveBeforeLeaving(): void {
		const { signal } = this.ended;
		document.addEventListener(
			"visibilitychange",
			() => {
				if (document.visibilityState === "hidden") void this.flush();
			},
			{ signal },
		);
		window.addEventListener(
			"beforeunload",
			(event) => {
				void this.flush();
				if (this.save.status !== "saved" || this.undownloaded) event.preventDefault();
			},
			{ signal },
		);
	}

	/** A pure read that re-runs when anything changes. */
	query<Q extends Query>(query: Q): Extract<QueryResult, { query: Q["query"] }> {
		void this.revision;
		return this.project.session.query(query);
	}

	/** Sees the state through another codebook (`null`: the one I code with). */
	view(codebook: string | null): void {
		if (codebook === this.viewing) return;
		this.project.session.setViewing(codebook);
		this.viewing = codebook;
		this.revision = this.project.session.revision();
	}

	/** One user action; saved right after. */
	execute(command: Command): Executed {
		if (this.replacing) throw new Error("The project is being replaced.");
		const executed = this.project.session.execute(command, now(), entropy());
		if (executed.revision !== this.revision) this.changed();
		return executed;
	}

	/** Makes an export and gives it to the browser to save. */
	download(request: ExportRequest): void {
		download(this.project.session.export(request));
	}

	/** Gives the whole project, with everyone's work, to the browser to save. */
	downloadProject(): void {
		const { session, projectId } = this.project;
		this.download(wholeProject());
		const { changes } = this;
		void recordDownloaded(projectId, session.files()).then(() => {
			if (this.changes === changes) this.undownloaded = false;
		});
	}

	/** Resolves when my work, and what is saved with it, is saved or could not be. */
	async flush(): Promise<void> {
		await Promise.all(this.savers.map((saver) => saver.flush()));
	}

	/**
	 * Keeps the project as it is, and puts these files in the place of all of its files (§5.5).
	 * Resolves to the project, opened again, and when it was kept. This session is over then, and
	 * also if it fails with `ReplacedLater`. If it fails otherwise, nothing has changed.
	 */
	async replace(
		files: ProjectFile[],
		step: Step,
	): Promise<{ project: OpenedProject; kept: number }> {
		const { projectId, session } = this.project;
		const me = session.query({ query: "project" }).coders.find((c) => c.id === this.coderId);
		this.replacing = true;
		try {
			await this.flush();
			if (this.save.status !== "saved")
				throw new Error("Your last changes are not saved, so nothing was done.");
			const kept = await keepEarlier(projectId, session.files(), { ...step, by: me?.name ?? "" });
			const project = await this.project.replace(files).catch(async (e) => {
				// One state too many does no harm, so this is not worth another message.
				if (!(e instanceof ReplacedLater)) await dropEarlier(projectId, kept).catch(() => {});
				throw e;
			});
			this.halt();
			return { project, kept };
		} catch (e) {
			if (e instanceof ReplacedLater) this.halt();
			else this.replacing = false;
			throw e;
		}
	}

	/** The same with files that are the project and units I add to it from a file of this name. */
	addUnits(files: ProjectFile[], file: string): Promise<{ project: OpenedProject; kept: number }> {
		forgetDownloaded(this.project.projectId, this.coderId);
		return this.replace(files, { what: "add", file });
	}

	/** The same with the project as it was when it was kept at `to`. */
	async returnTo(to: number): Promise<{ project: OpenedProject; kept: number }> {
		const { projectId } = this.project;
		const files = await readEarlier(projectId, to);
		// Others can have what I did since. The copy that did that is not the one I go on with.
		forgetCopies(projectId);
		return this.replace(files, { what: "return", to });
	}

	/** Lets go of the project. What could not be saved is lost. */
	async close(): Promise<void> {
		await this.flush();
		this.halt();
		await this.project.close();
	}

	/** Writes nothing more: the project is closed, or the core stopped. */
	halt(): void {
		for (const saver of this.savers) saver.stop();
		this.ended.abort();
	}
}
