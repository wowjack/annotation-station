<script lang="ts">
	// One change of a code since I coded units with it (SPEC §4.12), as the code is now.
	import type { CodeNews } from "$lib/core/types/CodeNews";
	import { moment } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import CodeChip from "./CodeChip.svelte";

	let { ws, news }: { ws: WorkspaceState; news: CodeNews } = $props();

	const said = $derived.by(() => {
		switch (news.change) {
			case "added":
				return "is new";
			case "described":
				return "is described anew";
			case "renamed":
				return "has a new name";
			case "merged":
				return news.into ? `is merged into "${news.into.name}"` : "is merged into another code";
			case "deleted":
				return "is deleted";
		}
	});
	const who = $derived.by(() => {
		if (news.by === null) return "";
		return news.by === ws.app.coderId ? "you, " : `${ws.nameOf(news.by)}, `;
	});
	const explains = $derived(news.change === "added" || news.change === "described");
</script>

<span class="flex flex-wrap items-baseline gap-x-1.5" data-testid="changed-code">
	<CodeChip name={news.name} color={news.color} inline />
	<span>{said}</span>
	<span class="text-xs text-muted-foreground">{who}{moment(news.t)}</span>
</span>
{#if explains && news.description}
	<p class="pl-1.5 break-words whitespace-pre-line text-muted-foreground">{news.description}</p>
{/if}
