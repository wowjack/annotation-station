/**
 * The reactive session the screens use (web/ARCHITECTURE.md §6.1): a core session, its
 * sync driver, and the state the UI shows. Components read through `query`, which
 * re-runs whenever `revision` changes.
 */
import type { ProjectFile } from "$lib/core";
import type { Command } from "$lib/core/types/Command";
import type { Executed } from "$lib/core/types/Executed";
import type { ExportRequest } from "$lib/core/types/ExportRequest";
import type { Query } from "$lib/core/types/Query";
import type { QueryResult } from "$lib/core/types/QueryResult";
import { download } from "$lib/download";
import { narrow } from "$lib/storage/store";
import { isDownloaded, recordProjectDownloaded } from "./downloads";
import { Driver, type DriverState } from "./driver";
import { entropy, now } from "./entropy";
import type { OpenedProject } from "./project";

export class AppSession {
	revision = $state(0);
	save = $state<DriverState>({
		status: "saved",
		blocked: null,
		writeError: null,
		permissionLost: false,
		revision: 0,
	});
	/** The user has read the "saving is blocked" message and continues in memory. */
	blockAcknowledged = $state(false);
	/**
	 * My work in a private working copy has changes that are not in my last download
	 * (§10). Always false for a project folder, where saving is enough.
	 */
	undownloaded = $state(false);

	private readonly driver: Driver;
	private readonly listeners: Array<() => void> = [];

	constructor(
		readonly project: OpenedProject,
		readonly coderId: string,
		private readonly releaseLock: () => void,
	) {
		this.driver = new Driver(project.session, narrow(project.store, coderId), (state) => {
			this.save = state;
			const changed = state.revision !== this.revision;
			this.revision = state.revision;
			if (changed) this.compareWithDownload();
		});
		this.revision = project.session.revision();
		this.compareWithDownload();
	}

	/** Whether the project lives in this browser, and not in a folder (SPEC §11). */
	get private(): boolean {
		return this.project.store.kind === "opfs";
	}

	private comparisons = 0;
	private closed = false;

	private compareWithDownload(): void {
		// A digest may finish after the project was closed, when the session is gone.
		if (!this.private || this.closed) return;
		const bytes = this.project.session.ownFileBytes();
		const turn = ++this.comparisons;
		void isDownloaded(this.project.projectId, this.coderId, bytes).then((yes) => {
			// Only the newest comparison counts.
			if (turn === this.comparisons) this.undownloaded = !yes;
		});
	}

	private async downloaded(files: ProjectFile[]): Promise<void> {
		await recordProjectDownloaded(this.project.projectId, files);
		this.compareWithDownload();
	}

	/** Gives my coder file to the browser to save, for the project's `coders/` folder. */
	downloadOwnFile(): void {
		const name = this.project.session.ownFileName();
		if (name === undefined) return;
		const bytes = this.project.session.ownFileBytes();
		download({ name, mime: "application/json", bytes });
		void this.downloaded([{ path: `coders/${name}`, bytes }]);
	}

	/** Starts syncing and follows the tab's visibility (§5.2). */
	start(): void {
		const onVisibility = () => {
			if (document.visibilityState === "visible") {
				this.driver.start();
			} else {
				void this.driver.flush();
				this.driver.pause();
			}
		};
		const onFocus = () => void this.driver.flush();
		const onBeforeUnload = (event: BeforeUnloadEvent) => {
			void this.driver.flush();
			if (this.hasUnsavedChanges() || this.undownloaded) {
				event.preventDefault();
			}
		};
		document.addEventListener("visibilitychange", onVisibility);
		window.addEventListener("focus", onFocus);
		window.addEventListener("beforeunload", onBeforeUnload);
		this.listeners.push(
			() => document.removeEventListener("visibilitychange", onVisibility),
			() => window.removeEventListener("focus", onFocus),
			() => window.removeEventListener("beforeunload", onBeforeUnload),
		);
		this.driver.start();
	}

	hasUnsavedChanges(): boolean {
		return this.save.status !== "saved";
	}

	/** A pure read that re-runs when anything changes. */
	query<Q extends Query>(query: Q): Extract<QueryResult, { query: Q["query"] }> {
		void this.revision;
		return this.project.session.query(query);
	}

	/** The codebook the state is seen through, if not the one I code with. */
	viewing = $state<string | null>(null);

	/** Sees the state through another codebook (`null`: the one I code with). */
	view(codebook: string | null): void {
		if (codebook === this.viewing) return;
		this.project.session.setViewing(codebook);
		this.viewing = codebook;
		this.revision = this.project.session.revision();
	}

	/** One user action; saved about two seconds later. */
	execute(command: Command): Executed {
		const executed = this.project.session.execute(command, now(), entropy());
		this.revision = this.project.session.revision();
		this.driver.commandDone();
		this.compareWithDownload();
		return executed;
	}

	/** Makes an export and gives it to the browser to save. */
	download(request: ExportRequest): void {
		download(this.project.session.export(request));
		// A bundle holds every coder's file as it is now.
		if (this.private && request.export === "bundle")
			void this.downloaded(this.project.session.projectFiles());
	}

	/** Runs a cycle now (for example after reconnecting the folder). */
	syncNow(): Promise<void> {
		return this.driver.flush();
	}

	/** Saves what can be saved and lets go of the project. Returns whether everything was saved. */
	async close(): Promise<boolean> {
		await this.driver.flush();
		const saved = !this.hasUnsavedChanges() || this.save.status === "blocked";
		this.driver.kill();
		this.closed = true;
		for (const remove of this.listeners.splice(0)) remove();
		this.releaseLock();
		this.project.session.free();
		return saved;
	}

	/** The core stopped: no more writes. */
	halt(): void {
		this.driver.kill();
	}
}
