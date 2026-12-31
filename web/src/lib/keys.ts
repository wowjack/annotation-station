/** Where the keyboard is: for screens that have a keyboard map (SPEC §4.6, §3.9), and others. */

/** What had the focus is gone. */
export const focusLost = (): boolean =>
	document.activeElement === null || document.activeElement === document.body;

/**
 * For the title of what comes in the place of what had the focus: the keyboard goes on from there,
 * and a screen reader reads it.
 */
export function goOnHere(element: HTMLElement): void {
	if (!focusLost()) return;
	element.tabIndex = -1;
	element.classList.add("outline-none");
	element.focus();
}

/**
 * Whether a dialog or a menu is open, which the keys are for then. Both stay in the page for a moment
 * when they close (`app.css`); only open ones count.
 */
export const dialogOpen = (): boolean =>
	document.querySelector(
		"[role='dialog'][data-state='open'], [role='menu'][data-state='open'], [role='alertdialog']",
	) !== null;

/**
 * Whether a key is not for the screen, because what is focused needs it itself. One can go on with
 * the keys after ticking something; among radio buttons, the arrows choose.
 */
export function isForField(e: KeyboardEvent): boolean {
	const target = e.target instanceof HTMLElement ? e.target : null;
	if (target?.closest("input[type='radio']")) return e.key.startsWith("Arrow");
	const field = "input:not([type='checkbox']), textarea, select, [contenteditable='true']";
	return target?.closest(field) != null;
}
