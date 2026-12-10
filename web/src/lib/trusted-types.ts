/**
 * Trusted Types (SECURITY.md §6.1): the Content-Security-Policy makes the browser refuse
 * any string given to an HTML or script sink unless a policy passes it. Svelte has its
 * own policy for its templates, which hold no data. This default policy is asked about
 * everything else and passes one thing: the cursor rule that paneforge puts in a `<style>`
 * element while a panel is dragged.
 */
const CURSOR_RULE = /^\*\{cursor: (?:ew|ns|[nesw])-resize!important;\}$/;

/** The string if it may pass, else `null`, which makes the browser throw. */
export function passHtml(html: string): string | null {
	return CURSOR_RULE.test(html) ? html : null;
}

interface TrustedTypes {
	createPolicy(name: string, rules: { createHTML: (html: string) => string | null }): unknown;
}

/** Call once, before the app starts. Does nothing in browsers without Trusted Types. */
export function installDefaultPolicy(): void {
	const { trustedTypes } = window as { trustedTypes?: TrustedTypes };
	trustedTypes?.createPolicy("default", { createHTML: passHtml });
}
