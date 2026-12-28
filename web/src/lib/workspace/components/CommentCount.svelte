<script lang="ts">
	// Says how many comments there are on a code or group, and opens them (SPEC §5.8).
	import MessageSquare from "@lucide/svelte/icons/message-square";
	import { Button } from "$lib/components/ui/button";
	import { count } from "$lib/text";

	let { comments, name, onclick }: { comments: number; name: string; onclick: () => void } =
		$props();

	const label = $derived(`${count(comments, "comment")} on ${name}`);
</script>

<Button
	variant="ghost"
	size="xs"
	class="gap-0.5 px-1 tabular-nums"
	title={label}
	aria-label={label}
	data-comments
	{onclick}
>
	<MessageSquare aria-hidden="true" />{comments}
</Button>
