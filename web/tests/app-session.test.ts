import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { ImportJob, unpackBundle } from "$lib/core";
import type { Command } from "$lib/core/types";
import { MergeState } from "$lib/merge/state.svelte";
import { AppSession } from "$lib/session/app-session.svelte";
import { recordDownloaded } from "$lib/session/downloads";
import { keepEarlier, listEarlier } from "$lib/session/earlier";
import { rememberedCopy, rememberedIdentity } from "$lib/session/identity";
import { addProject, openProject } from "$lib/session/projects";
import type { SaveState } from "$lib/session/saver";
import {
	newBrowser,
	newProject,
	refuseLocalStorage,
	saved,
	show,
	T,
	tell,
	withCoder,
} from "./browser";
import type { FakeDir, FakeFile } from "./fake-fs";
import { bytes, entropy, loadCore } from "./wasm";

let opfs: FakeDir;

beforeAll(loadCore);
beforeEach(() => {
	opfs = newBrowser();
});
afterEach(() => {
	vi.useRealTimers();
	vi.restoreAllMocks();
	vi.unstubAllGlobals();
});

const full = new DOMException("The quota has been exceeded.", "QuotaExceededError");
const create = (name: string): Command => ({ command: "create_node", kind: "code", name });
const codesOf = (app: AppSession) => app.query({ query: "codebook" }).tree.map((n) => n.name);

/** Alex joins a new project, in which there is the code Hope. */
async function alexBegins(): Promise<AppSession> {
	const app = await AppSession.begin(await addProject(newProject()), { kind: "new", name: "Alex" });
	app.execute(create("Hope"));
	await app.flush();
	return app;
}

/** My coder file as it is stored. */
function myFile(app: AppSession): FakeFile {
	const file = opfs.file(`projects/${app.project.projectId}/coders/${app.coderId}.json`);
	if (!file) throw new Error("my file is missing");
	return file;
}

/** What is stored as well as what is in the session, which has to be the same once it is saved. */
async function isStored(app: AppSession): Promise<boolean> {
	const files = JSON.stringify(show(await app.project.store.files()));
	return files === JSON.stringify(show(app.project.session.files()));
}

const allIn = (dir: FakeDir, path: string): FakeDir["children"] | undefined => {
	let found: FakeDir | undefined = dir;
	for (const name of path.split("/")) {
		const next: unknown = found?.children.get(name);
		found = next as FakeDir | undefined;
	}
	return found?.children;
};

describe("a coder who begins", () => {
	it("is stored and remembered before they can do anything", async () => {
		const project = await addProject(newProject());
		const app = await AppSession.begin(project, { kind: "new", name: "Alex" });
		expect(app.save).toEqual({ status: "saved", error: null });
		expect(app.undownloaded).toBe(true);
		expect(await isStored(app)).toBe(true);
		expect(rememberedIdentity(project.projectId)).toBe(app.coderId);
		const copy = project.session.copyNumber();
		expect(rememberedCopy(project.projectId, app.coderId)).toBe(copy);
		await app.close();

		const again = await AppSession.begin(await openProject(project.projectId), {
			kind: "existing",
			coder: app.coderId,
		});
		expect(again.project.session.copyNumber()).toBe(copy);
		expect(again.unsaved).toBe(false);
		expect(again.undownloaded).toBe(true);
		await again.close();
	});

	it("does not damage the project if their first file cannot be written", async () => {
		const project = await addProject(newProject());
		const createWritable = vi
			.spyOn(Object.getPrototypeOf(opfs.put("x", "")), "createWritable")
			.mockRejectedValue(full);
		const app = await AppSession.begin(project, { kind: "new", name: "Alex" });
		expect(app.save).toEqual({ status: "not_saved", error: full.message });
		expect(app.unsaved).toBe(true);
		// The browser made the file all the same, empty.
		expect(myFile(app).content.length).toBe(0);
		await app.close();
		createWritable.mockRestore();

		const opened = await openProject(project.projectId);
		expect(opened.session.query({ query: "project" }).coders).toEqual([]);
		const bo = await AppSession.begin(opened, { kind: "new", name: "Bo" });
		expect(bo.save.status).toBe("saved");
		await bo.close();
	});
});

describe("seeing the state through another codebook", () => {
	it("asks everything again, and changes nothing", async () => {
		const app = await alexBegins();
		const { created } = app.execute({ command: "create_codebook", name: "Round 2" });
		const [codebook = ""] = created;
		const { revision, changes } = app;
		app.view(codebook);
		expect([app.viewing, codesOf(app)]).toEqual([codebook, []]);
		expect(app.revision).not.toBe(revision);
		expect(app.changes).toBe(changes);
		const seen = app.revision;
		app.view(codebook);
		expect(app.revision).toBe(seen);
		app.view(null);
		expect([app.viewing, codesOf(app)]).toEqual([null, ["Hope"]]);
		// What is no codebook is refused, not taken for mine.
		for (const no of ["", "b_9999999999"]) expect(() => app.view(no)).toThrow();
		expect(app.viewing).toBeNull();
		await app.close();
	});
});

describe("leaving the page", () => {
	it("saves at once when the page is hidden", async () => {
		const app = await alexBegins();
		vi.useFakeTimers();
		app.execute(create("Fear"));
		tell("document", "visibilitychange");
		expect(app.save.status).toBe("unsaved"); // it is still seen
		(document as { visibilityState: string }).visibilityState = "hidden";
		tell("document", "visibilitychange");
		expect(app.save.status).toBe("saving");
		await vi.advanceTimersByTimeAsync(0);
		expect(app.save.status).toBe("saved");
		expect(await isStored(app)).toBe(true);
		await app.close();
	});

	it("is asked about while anything is not saved or not downloaded, and only then", async () => {
		const app = await alexBegins();
		expect(tell("window", "beforeunload")).toBe(false);
		app.downloadProject();
		await vi.waitFor(() => expect(app.undownloaded).toBe(false));
		expect(tell("window", "beforeunload")).toBe(true);

		// What I decide about a merge is saved like my work, in a file of its own.
		let problem: Error | null = full;
		const states: SaveState[] = [];
		const other = app.saves(
			async () => {
				if (problem) throw problem;
			},
			(state) => states.push(state),
		);
		other.changed();
		await app.flush();
		expect(states.at(-1)?.status).toBe("not_saved");
		expect(app.save.status).toBe("saved");
		expect(app.unsaved).toBe(true);
		expect(tell("window", "beforeunload")).toBe(false);
		await app.flush(); // the page tried it once more
		problem = null;
		await app.flush();
		expect(app.unsaved).toBe(false);
		expect(tell("window", "beforeunload")).toBe(true);

		app.execute(create("Fear"));
		expect(tell("window", "beforeunload")).toBe(false);
		await app.close();
		expect(tell("window", "beforeunload")).toBe(true); // it is closed
	});
});

describe("downloading the project", () => {
	it("gives everything, saved or not, and is remembered for exactly that", async () => {
		const app = await alexBegins();
		app.execute(create("Fear"));
		app.downloadProject();
		const files = show(app.project.session.files());
		// This comes while the first download is still being recorded.
		app.execute(create("Joy"));
		app.downloadProject();
		await vi.waitFor(() => expect(app.undownloaded).toBe(false));
		const given = await Promise.all(
			saved.map(async ({ blob }) => show(unpackBundle(new Uint8Array(await blob.arrayBuffer())))),
		);
		expect(given).toEqual([files, show(app.project.session.files())]);
		app.execute(create("Rage"));
		expect(app.undownloaded).toBe(true);
		await app.close();
	});

	it("records two downloads in their order", async () => {
		const app = await alexBegins();
		const digest = crypto.subtle.digest.bind(crypto.subtle);
		// The first one takes longer.
		let delay = 20;
		vi.spyOn(crypto.subtle, "digest").mockImplementation(async (algorithm, data) => {
			const wait = delay;
			delay = 0;
			await new Promise((done) => setTimeout(done, wait));
			return digest(algorithm, data);
		});
		app.downloadProject();
		app.execute(create("Fear"));
		app.downloadProject();
		await vi.waitFor(() => expect(app.undownloaded).toBe(false));
		await app.close();
		const again = await AppSession.begin(await openProject(app.project.projectId), {
			kind: "existing",
			coder: app.coderId,
		});
		expect(again.undownloaded).toBe(false);
		await again.close();
	});

	it("goes on asking for it if it cannot be recorded", async () => {
		const app = await alexBegins();
		const logged = vi.spyOn(console, "error").mockImplementation(() => {});
		vi.spyOn(crypto.subtle, "digest").mockRejectedValueOnce(new Error("no digest"));
		app.downloadProject();
		await vi.waitFor(() => expect(logged).toHaveBeenCalled());
		expect(app.undownloaded).toBe(true);
		app.downloadProject();
		await vi.waitFor(() => expect(app.undownloaded).toBe(false));
		await app.close();
	});
});

describe("replacing the project", () => {
	/** What this browser remembers of the project beside its files. */
	const remembered = () => ({ ...localStorage });

	/** The project with a unit more. */
	function withUnit(app: AppSession) {
		const job = new ImportJob("more.csv", bytes("text\nthree\n"), 1);
		const how = { update: false, repeat: false };
		const files = job.addTo(app.project.session, "long-table", {}, how, T + 9, entropy(60));
		job.free();
		return files;
	}

	it("remembers everything as before if nothing was replaced", async () => {
		const app = await alexBegins();
		const { projectId } = app.project;
		const files = app.project.session.files();
		await recordDownloaded(projectId, files);
		const kept = await keepEarlier(projectId, files, { what: "merge", file: "a", by: "Alex" });
		const before = remembered();
		expect(Object.keys(before)).toHaveLength(3);
		const more = withUnit(app);

		const createWritable = vi
			.spyOn(Object.getPrototypeOf(opfs.put("x", "")), "createWritable")
			.mockRejectedValue(full);
		await expect(app.addUnits(more, "more.csv")).rejects.toBe(full);
		expect(remembered()).toEqual(before);
		await expect(app.returnTo(kept)).rejects.toBe(full);
		expect(remembered()).toEqual(before);
		// The state that could not be kept left nothing behind.
		expect([...(allIn(opfs, `earlier/${projectId}`)?.keys() ?? [])].sort()).toEqual([
			`${kept}.json`,
			`${kept}.zip`,
		]);

		// Nor is anything replaced while my last changes are not saved.
		app.execute(create("Fear"));
		await expect(app.returnTo(kept)).rejects.toThrow("not saved");
		expect(remembered()).toEqual(before);
		createWritable.mockRestore();

		await expect(app.returnTo(kept + 1)).rejects.toThrow("no longer in this browser");
		expect(remembered()).toEqual(before);
		// The session goes on.
		app.execute(create("Joy"));
		await app.flush();
		expect(app.save.status).toBe("saved");
		expect(await isStored(app)).toBe(true);
		await app.close();
	});

	it.each([
		["add", "downloaded"],
		["return", "copy"],
	])("forgets what is not true of the new files before they are the project: %s", async (what, forgotten) => {
		const app = await alexBegins();
		const { projectId } = app.project;
		const files = app.project.session.files();
		await recordDownloaded(projectId, files);
		const kept = await keepEarlier(projectId, files, { what: "merge", file: "a", by: "Alex" });
		const more = withUnit(app);
		// From when they are all there, they are the project, even if the browser is closed.
		const known: boolean[] = [];
		const change = opfs.clock.change.bind(opfs.clock);
		opfs.clock.change = () => {
			const there = opfs.file(`pending/${projectId}/project.zip`)?.content.length ?? 0;
			const keys = Object.keys(localStorage);
			if (there > 0) known.push(keys.some((key) => key.includes(`/${forgotten}/`)));
			change();
		};
		expect(Object.keys(localStorage).join()).toContain(`/${forgotten}/`);
		const { project } = await (what === "add" ? app.addUnits(more, "m.csv") : app.returnTo(kept));
		expect(known.length).toBeGreaterThan(1);
		expect(new Set(known)).toEqual(new Set([false]));
		await project.close();
	});

	it("works where the browser refuses localStorage", async () => {
		refuseLocalStorage();
		const app = await alexBegins();
		const { projectId, session } = app.project;
		const step = { what: "merge", file: "a", by: "Alex" } as const;
		const kept = await keepEarlier(projectId, session.files(), step);
		app.execute(create("Fear"));
		const { project } = await app.returnTo(kept);
		const again = await AppSession.begin(project, { kind: "existing", coder: app.coderId });
		expect(codesOf(again)).toEqual(["Hope"]);
		await again.close();
	});

	it("is one thing at a time, and nothing else can be done meanwhile", async () => {
		const app = await alexBegins();
		const { projectId, session } = app.project;
		const files = withUnit(app);
		const before = remembered();
		const replaced = app.addUnits(files, "more.csv");
		const during = remembered();
		const refused = "being replaced";
		await expect(app.addUnits(files, "more.csv")).rejects.toThrow(refused);
		await expect(app.replace(files, { what: "merge", file: "a" })).rejects.toThrow(refused);
		expect(remembered()).toEqual(during);
		expect(during).toEqual(before); // nothing was downloaded yet
		expect(() => app.execute(create("Fear"))).toThrow(refused);
		expect(() => app.view("b_0000000000")).toThrow(refused);
		expect(() => app.downloadProject()).toThrow(refused);
		expect(saved).toEqual([]);
		const { project } = await replaced;
		expect(await listEarlier(projectId)).toHaveLength(1);
		expect(project.session).not.toBe(session);
		await expect(app.project.replace(files)).rejects.toThrow("not open any more");
		await project.close();
	});

	it("does not let go of the project if it is closed meanwhile", async () => {
		const app = await alexBegins();
		const { projectId } = app.project;
		const replaced = app.project.replace(withUnit(app));
		const closed = app.project.close();
		const project = await replaced;
		await closed;
		expect(project.session.query({ query: "project" }).units).toBe(3);
		await expect(openProject(projectId)).rejects.toThrow("another tab");
		await project.close();
		await (await openProject(projectId)).close();
	});

	it("is closed after all if it could not be replaced", async () => {
		const app = await alexBegins();
		const { projectId } = app.project;
		const files = withUnit(app);
		const createWritable = vi
			.spyOn(Object.getPrototypeOf(opfs.put("x", "")), "createWritable")
			.mockRejectedValue(full);
		const replaced = app.project.replace(files);
		const closed = app.project.close();
		await expect(replaced).rejects.toBe(full);
		await closed;
		createWritable.mockRestore();
		await (await openProject(projectId)).close();
	});

	it("ignores a file that is dropped meanwhile, and afterwards", async () => {
		const app = await alexBegins();
		const merge = new MergeState(app);
		const { zip } = withCoder(app.project.session.files(), "Bo", 40);
		const replaced = merge.replace("Adding units…", async () => {
			await merge.choose(zip);
			expect([merge.review, merge.error]).toEqual([null, null]);
			return app.addUnits(withUnit(app), "more.csv");
		});
		const { project } = (await replaced) ?? {};
		if (!project) throw new Error("not replaced");
		// The page is still there for a moment, but its session is over.
		expect(merge.busy).not.toBeNull();
		await merge.choose(zip);
		await merge.look();
		expect([merge.review, merge.error]).toEqual([null, null]);
		merge.end();
		await project.close();
	});

	it("can be done again after it failed", async () => {
		const app = await alexBegins();
		const merge = new MergeState(app);
		const failed = await merge.replace("Adding units…", async () => {
			throw full;
		});
		expect([failed, merge.busy, merge.error]).toEqual([null, null, full.message]);
		merge.end();
		await app.close();
	});
});
