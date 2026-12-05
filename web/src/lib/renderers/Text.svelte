<script lang="ts">
	// The `text` renderer: whitespace kept, long lines wrapped, search matches marked.
	// Segments are text nodes; nothing is ever inserted as HTML.
	import type { RendererProps } from "./registry";

	let { value, search }: RendererProps = $props();

	const segments = $derived.by(() => {
		const query = search?.trim() ? search : null;
		if (!query) return [{ text: value, match: false }];
		const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
		const out: { text: string; match: boolean }[] = [];
		let at = 0;
		for (const m of value.matchAll(pattern)) {
			const start = m.index ?? 0;
			if (m[0].length === 0) break;
			if (start > at) out.push({ text: value.slice(at, start), match: false });
			out.push({ text: m[0], match: true });
			at = start + m[0].length;
		}
		if (at < value.length || out.length === 0) out.push({ text: value.slice(at), match: false });
		return out;
	});
</script>

<div class="break-words whitespace-pre-wrap">
	{#each segments as segment, i (i)}
		{#if segment.match}
			<mark class="rounded-sm bg-yellow-200 text-inherit dark:bg-yellow-700">{segment.text}</mark>
		{:else}
			{segment.text}
		{/if}
	{/each}
</div>
