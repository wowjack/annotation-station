import type { CommentedOn } from "$lib/core/types/CommentedOn";

/** The id of the box in which a new comment on something is written (SPEC §4.2, §5.8). */
export const commentBox = (on: CommentedOn): string =>
	on.kind === "unit" ? `comment-${on.unit}` : `comment-on-${on.node}`;
