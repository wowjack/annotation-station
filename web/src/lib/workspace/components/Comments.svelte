<script lang="ts">
	// The comments on a unit (SPEC §4.2): threads one level deep under each reviewer's name, a
	// reply box per thread, editing and deleting one's own, and a box for a new comment last.
	import { untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import type { CommentedOn } from "$lib/core/types/CommentedOn";
	import type { CommentInfo } from "$lib/core/types/CommentInfo";
	import type { PageUnit } from "$lib/core/types/PageUnit";
	import Rich from "$lib/renderers/Rich.svelte";
	import { moment } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import CommentBox from "./CommentBox.svelte";

	let { ws, unit }: { ws: WorkspaceState; unit: PageUnit } = $props();

	const me = $derived(ws.app.coderId);
	const on = $derived<CommentedOn>({ kind: "unit", unit: unit.id });

	/** Each thread with its replies, in the order the core lists them. */
	const threads = $derived.by(() => {
		const out: { root: CommentInfo; replies: CommentInfo[] }[] = [];
		for (const c of unit.comments) {
			if (c.reply_to === null) out.push({ root: c, replies: [] });
			else out.find((t) => t.root.id === c.reply_to)?.replies.push(c);
		}
		return out;
	});

	/** The thread being answered, the comment being edited or about to be deleted. */
	let replying = $state<string | null>(null);
	let replyText = $state("");
	let editing = $state<string | null>(null);
	let editText = $state("");
	let deleting = $state<string | null>(null);
	/** The new comment being written, kept by the workspace while other units are shown. */
	let draft = $state(untrack(() => ws.commentDrafts.get(unit.id) ?? ""));

	$effect(() => {
		if (draft) ws.commentDrafts.set(unit.id, draft);
		else ws.commentDrafts.delete(unit.id);
	});

	function execute(command: Parameters<typeof ws.app.execute>[0]): boolean {
		return ws.run(() => ws.app.execute(command));
	}

	function reply(thread: string) {
		replying = thread;
		replyText = "";
		editing = deleting = null;
	}

	function edit(c: CommentInfo) {
		editing = c.id;
		editText = c.text;
		replying = deleting = null;
	}
</script>

{#snippet comment(c: CommentInfo, thread: string)}
	<div class="flex flex-col gap-0.5" data-testid="comment" data-comment={c.id}>
		<div class="flex flex-wrap items-baseline gap-x-2 text-xs">
			{#if c.deleted || c.left_out}
				<span class="text-muted-foreground italic"
					>{c.deleted ? "Deleted comment" : "Comment left out"}</span
				>
			{:else}
				<span class="font-medium" data-testid="comment-author">{ws.nameOf(c.coder)}</span>
				<time class="text-muted-foreground" datetime={new Date(c.posted).toISOString()}
					>{moment(c.posted)}</time
				>
				{#if c.edited !== null}
					<span class="text-muted-foreground" title={`Edited ${moment(c.edited)}`}>(edited)</span>
				{/if}
			{/if}
		</div>
		{#if editing === c.id}
			<CommentBox
				{ws}
				id={`edit-${c.id}`}
				label="Edit comment"
				submit="Save"
				bind:value={editText}
				focus
				onsubmit={(text) => {
					const done = execute({ command: "edit_comment", comment: c.id, text });
					if (done) editing = null;
					return done;
				}}
				oncancel={() => (editing = null)}
			/>
		{:else if !c.deleted && !c.left_out}
			<p class="text-sm whitespace-pre-wrap" data-testid="comment-text">
				<Rich text={c.text} codes={ws.codeLookup} search={null} />
			</p>
			{#if deleting === c.id}
				<div class="flex items-center gap-2 text-xs" role="group" aria-label="Delete this comment?">
					<span>Delete this comment?</span>
					<Button
						variant="destructive"
						size="xs"
						onclick={() => {
							if (execute({ command: "delete_comment", comment: c.id })) deleting = null;
						}}
						>Delete</Button
					>
					<Button variant="ghost" size="xs" onclick={() => (deleting = null)}>Cancel</Button>
				</div>
			{:else}
				<div class="-ml-2 flex gap-1">
					<Button variant="ghost" size="xs" onclick={() => reply(thread)}>Reply</Button>
					{#if c.coder === me}
						<Button variant="ghost" size="xs" onclick={() => edit(c)}>Edit</Button>
						<Button
							variant="ghost"
							size="xs"
							onclick={() => {
								deleting = c.id;
								replying = editing = null;
							}}
							>Delete</Button
						>
					{/if}
				</div>
			{/if}
		{/if}
	</div>
{/snippet}

<div class="flex flex-col gap-3" role="group" aria-label="Comments" data-testid="comments">
	{#each threads as { root, replies } (root.id)}
		<article class="flex flex-col gap-2" data-testid="comment-thread">
			{@render comment(root, root.id)}
			{#if replies.length > 0 || replying === root.id}
				<div class="ml-3 flex flex-col gap-2 border-l-2 pl-3" data-testid="replies">
					{#each replies as r (r.id)}
						{@render comment(r, root.id)}
					{/each}
					{#if replying === root.id}
						<CommentBox
							{ws}
							id={`reply-${root.id}`}
							label={`Reply to ${ws.nameOf(root.coder)}`}
							submit="Reply"
							bind:value={replyText}
							focus
							onsubmit={(text) => {
								const done = execute({
									command: "add_comment",
									on,
									text,
									reply_to: root.id,
								});
								if (done) replying = null;
								return done;
							}}
							oncancel={() => (replying = null)}
						/>
					{/if}
				</div>
			{/if}
		</article>
	{/each}
	<CommentBox
		{ws}
		id={`comment-${unit.id}`}
		label="Write a comment"
		submit="Comment"
		bind:value={draft}
		onsubmit={(text) => execute({ command: "add_comment", on, text })}
	/>
</div>
