/** Where a new project is kept: in this browser, or in a folder if the browser can (SPEC §11). */
import type { ProjectFile } from "$lib/core";
import { isCancelled, messageOf } from "$lib/errors";
import {
	checkDestination,
	FolderError,
	type OpenedProject,
	openProject,
	writeNewProject,
} from "$lib/session/project";
import { importProject } from "$lib/session/working-copy";
import { canKeepWorkingCopies, canOpenFolders } from "$lib/storage/capabilities";
import { DirectoryHandleStore } from "$lib/storage/directory-handle-store";
import { rememberRecent } from "$lib/storage/recent";

async function pickFolder(): Promise<DirectoryHandleStore | null> {
	const handle = await window.showDirectoryPicker?.({
		id: "annotation-station-new",
		mode: "readwrite",
	});
	return handle ? new DirectoryHandleStore(handle, "folder") : null;
}

export class Destination {
	/** Whether this browser can open folders, and whether it can keep projects itself. */
	readonly folders = canOpenFolders();
	keeps = $state(true);
	place = $state<"browser" | "folder">("browser");
	/** The empty folder chosen. */
	folder = $state.raw<DirectoryHandleStore | null>(null);
	error = $state<FolderError | null>(null);
	readonly ready = $derived(this.place === "browser" || this.folder !== null);

	constructor() {
		void canKeepWorkingCopies().then((able) => {
			this.keeps = able;
			if (!able) this.place = "folder";
		});
	}

	async choose(): Promise<void> {
		this.error = null;
		try {
			const store = await pickFolder();
			if (!store) return;
			this.folder = null;
			await checkDestination(store);
			this.folder = store;
		} catch (e) {
			if (isCancelled(e)) return;
			this.error = e instanceof FolderError ? e : new FolderError(messageOf(e));
		}
	}

	/** Opens the project that is already in a folder, which has to be picked again. */
	async openInstead(): Promise<OpenedProject | null> {
		try {
			const store = await pickFolder();
			return store ? await openProject(store, true) : null;
		} catch (e) {
			if (!isCancelled(e)) this.error = new FolderError(messageOf(e));
			return null;
		}
	}

	/** Puts the new project's files where the project lives, and opens it. */
	async store(files: ProjectFile[]): Promise<OpenedProject> {
		if (this.place === "browser") return importProject(files);
		if (!this.folder) throw new FolderError("Choose a folder first.");
		await writeNewProject(this.folder, files);
		const project = await openProject(this.folder);
		await rememberRecent({
			projectId: project.projectId,
			name: project.name,
			handle: this.folder.handle,
			lastOpened: Date.now(),
		});
		return project;
	}
}
