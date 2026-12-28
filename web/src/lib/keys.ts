/** Where the keyboard is: for screens that have a keyboard map (SPEC §4.6, §3.9), and others. */

/** What had the focus is gone. Whoever took it away says where the keyboard goes on. */
export const focusLost = (): boolean => document.activeElement === document.body;

/** A dialog stays in the page for a moment when it closes (`app.css`); only open ones count. */
export const dialogOpen = (): boolean =>
	document.querySelector("[role='dialog'][data-state='open'], [role='alertdialog']") !== null;

/**
 * Whether a key is not for the screen, because what is focused needs it itself. One can go on with the keys after ticking
 * something; among radio buttons, the arrows choose.
 */
export function isForField(e: KeyboardEvent): boolean {
	const target = e.target instanceof HTMLElement ? e.target : null;
	if (target?.closest("input[type='radio']")) return e.key.startsWith("Arrow");
	const field = "input:not([type='checkbox']), textarea, select, [contenteditable='true']";
	return target?.closest(field) != null;
}
