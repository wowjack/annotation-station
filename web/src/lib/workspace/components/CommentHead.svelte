<script lang="ts">
	// Who wrote a comment and when, or that it is not shown and why its replies are.
	import type { CommentInfo } from "$lib/core/types/CommentInfo";
	import { moment } from "$lib/text";

	let { comment, author }: { comment: CommentInfo; author: string } = $props();
</script>

<div class="flex flex-wrap items-baseline gap-x-2 text-xs">
	{#if comment.deleted || comment.left_out}
		<span class="text-muted-foreground italic"
			>{comment.deleted ? "Deleted comment" : "Comment left out"}</span
		>
	{:else}
		<span class="font-medium" data-testid="comment-author">{author}</span>
		<time class="text-muted-foreground" datetime={new Date(comment.posted).toISOString()}
			>{moment(comment.posted)}</time
		>
		{#if comment.edited !== null}
			<span class="text-muted-foreground" title={`Edited ${moment(comment.edited)}`}>(edited)</span>
		{/if}
	{/if}
	{#if comment.about && comment.reply_to === null}
		<span
			class="text-muted-foreground"
			title={`"${comment.about.name}" is merged into this one`}
			data-testid="comment-about"
			>about "{comment.about.name}"</span
		>
	{/if}
</div>
