/** Choosing who "I" am for an opened project (web/ARCHITECTURE.md §5.3–§5.4). */
import type { Identity } from "$lib/core/types/Identity";
import { AppSession } from "./app-session.svelte";
import { entropy, now } from "./entropy";
import { joinProject, lockCoder, rememberIdentity } from "./identity";
import type { OpenedProject } from "./project";

/**
 * Sets the identity under the per-coder tab lock and starts syncing. Resolves to `null`
 * when the coder already has the project open in another tab of this browser.
 */
export async function begin(project: OpenedProject, who: Identity): Promise<AppSession | null> {
	let release: (() => void) | null;
	let coderId: string;
	// A new coder's id, and which coder Consensus is, are known once the identity is set.
	if (who.kind === "existing") {
		release = await lockCoder(project.projectId, who.coder);
		if (release === null) return null;
		coderId = project.session.setIdentity(who, now(), entropy());
	} else {
		coderId = project.session.setIdentity(who, now(), entropy());
		release = await lockCoder(project.projectId, coderId);
		if (release === null) return null;
	}
	rememberIdentity(project.projectId, coderId);
	// Nobody may import into or delete a working copy while it is open.
	const leave = project.store.kind === "opfs" ? await joinProject(project.projectId) : null;
	const app = new AppSession(project, coderId, () => {
		release();
		leave?.();
	});
	app.start();
	return app;
}
