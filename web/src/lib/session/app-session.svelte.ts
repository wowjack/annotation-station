/**
 * The reactive session the screens use (web/ARCHITECTURE.md §6.1): a core session, what
 * saves it, and the state the UI shows. Components read through `query`, which re-runs
 * whenever `revision` changes.
 */
import type { Command } from "$lib/core/types/Command";
import type { Executed } from "$lib/core/types/Executed";
import type { ExportRequest } from "$lib/core/types/ExportRequest";
import type { Identity } from "$lib/core/types/Identity";
import type { Query } from "$lib/core/types/Query";
import type { QueryResult } from "$lib/core/types/QueryResult";
import { download } from "$lib/download";
import { recordDownloaded, undownloadedCoders, wholeProject } from "./downloads";
import { entropy, now } from "./entropy";
import { rememberedCopy, rememberIdentity } from "./identity";
import type { OpenedProject } from "./projects";
import { Saver, type SaveState } from "./saver";

export class AppSession {
	revision = $state(0);
	save = $state<SaveState>({ status: "saved", error: null });
	/** My work has changes that are only in this browser (§10). */
	undownloaded = $state(false);
	/** The codebook the state is seen through, if not the one I code with. */
	viewing = $state<string | null>(null);

	private readonly saver: Saver;
	/** Ends when the project is closed. */
	private readonly ended = new AbortController();
	private commands = 0;

	private constructor(
		readonly project: OpenedProject,
		readonly coderId: string,
	) {
		this.revision = project.session.revision();
		// All that is ever written while a project is open: my own file.
		this.saver = new Saver(
			async () => {
				const mine = project.session.ownFile();
				await project.store.write(mine.path, mine.bytes);
			},
			(state) => {
				this.save = state;
			},
		);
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
		this.commands += 1;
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
		const { commands } = this;
		void recordDownloaded(projectId, session.files()).then(() => {
			if (this.commands === commands) this.undownloaded = false;
		});
	}

	/** Resolves when my work is saved, or could not be. */
	flush(): Promise<void> {
		return this.saver.flush();
	}

	/** Lets go of the project. What could not be saved is lost. */
	async close(): Promise<void> {
		await this.flush();
		this.halt();
		await this.project.close();
	}

	/** Writes nothing more: the project is closed, or the core stopped. */
	halt(): void {
		this.saver.stop();
		this.ended.abort();
	}
}
