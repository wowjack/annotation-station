/** What the dialogs about the codebook's nodes are open for. */

/** The form for a new or changed node (`NodeDialog`). */
export type NodeForm =
	| { kind: "create"; nodeKind: "code" | "group"; parent: string | null }
	| { kind: "edit"; id: string };

/** The question before a larger change of one (`ConfirmDialog`). */
export type NodeQuestion = { kind: "delete" | "merge" | "move"; id: string };
