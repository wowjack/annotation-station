/** Whether a key is meant for the screen, for those that have a keyboard map (SPEC §4.6, §3.9). */

/** Dialogs stay in the page while they animate closed; only open ones count. */
export const dialogOpen = (): boolean =>
	document.querySelector("[role='dialog'][data-state='open'], [role='alertdialog']") !== null;

/**
 * Whether what is focused needs the key itself. One can go on with the keys after ticking
 * something; among radio buttons, the arrows choose.
 */
export function isForField(e: KeyboardEvent): boolean {
	const target = e.target instanceof HTMLElement ? e.target : null;
	if (target?.closest("input[type='radio']")) return e.key.startsWith("Arrow");
	const field = "input:not([type='checkbox']), textarea, select, [contenteditable='true']";
	return target?.closest(field) != null;
}
