/**
 * Where the coder was, remembered in this browser for the next time the project opens here
 * (web/ARCHITECTURE.md §6.3). Never a unit id, a filter or a field: those can hold study data,
 * which stays out of browser storage (SECURITY.md §7).
 */
import type { Layout } from "$lib/core/types";
import { store, stored } from "$lib/storage/local";

export interface Remembered {
	/** The position among all units. */
	position: number | null;
	layout: Layout | null;
	/** The order of the groups, as places in the setup's `group_by`; `null` if unchanged. */
	groups: number[] | null;
	/** Whether the codebook shows everyone side by side; `null` if never chosen. */
	sideBySide: boolean | null;
	/** Whether the full code is shown in the place of the changes. */
	fullCode: boolean;
}

const LAYOUTS: Layout[] = ["focus", "list", "table"];
const isPlace = (n: unknown): n is number => Number.isSafeInteger(n) && (n as number) >= 0;

const storageKey = (projectId: string) => `annotation-station/workspace/${projectId}`;

export function remembered(projectId: string): Remembered {
	try {
		const parsed: unknown = JSON.parse(stored(storageKey(projectId)) ?? "null");
		if (parsed && typeof parsed === "object") {
			const { position, layout, groups, sideBySide, fullCode } = parsed as Record<string, unknown>;
			return {
				position: isPlace(position) ? position : null,
				layout: LAYOUTS.find((l) => l === layout) ?? null,
				groups: Array.isArray(groups) && groups.every(isPlace) ? groups : null,
				sideBySide: typeof sideBySide === "boolean" ? sideBySide : null,
				fullCode: fullCode === true,
			};
		}
	} catch {
		// Unreadable: start fresh.
	}
	return { position: null, layout: null, groups: null, sideBySide: null, fullCode: false };
}

export const remember = (projectId: string, where: Remembered): void =>
	store(storageKey(projectId), JSON.stringify(where));
