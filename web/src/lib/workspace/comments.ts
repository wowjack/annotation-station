import type { CommentedOn } from "$lib/core/types/CommentedOn";
import type { CommentInfo } from "$lib/core/types/CommentInfo";
import { count } from "$lib/text";

/** The id of the box in which a new comment on something is written (SPEC §4.2, §5.8). */
export const commentBox = (on: CommentedOn): string =>
	on.kind === "unit" ? `comment-${on.unit}` : `comment-on-${on.node}`;

/** How many comments one can read, in words; the others are listed only to keep their replies' place. */
export function toRead(comments: CommentInfo[]): string | null {
	const n = comments.filter((c) => !c.deleted && !c.left_out).length;
	return n === 0 ? null : count(n, "comment");
}
