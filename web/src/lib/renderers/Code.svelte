<script lang="ts">
	// The `code` renderer (SPEC §6.4): monospace with line numbers and syntax colors. The
	// value is drawn plain at once and colored when Shiki has tokenized it.
	import CodeLine from "./CodeLine.svelte";
	import { Highlight, splitLines } from "./highlight.svelte";
	import type { Language } from "./languages";
	import type { RendererProps } from "./registry";

	let { value, options, note = null }: RendererProps & { note?: string | null } = $props();

	const language = $derived(options.language as Language);
	const lines = $derived(splitLines(value));
	const colors = new Highlight(() => ({ code: value, language }));
</script>

<div
	class="overflow-x-auto rounded-md border bg-background py-1 font-mono text-xs"
	data-testid="code"
	data-colored={colors.lines !== null}
>
	{#if note}
		<p class="px-2 pb-1 font-sans text-muted-foreground" data-testid="code-note">{note}</p>
	{/if}
	<table class="min-w-full border-collapse">
		<tbody>
			{#each lines as line, i (i)}
				<tr>
					<td
						class="px-2 text-right align-top text-muted-foreground select-none"
						aria-hidden="true"
					>
						{i + 1}
					</td>
					<td class="pr-2 whitespace-pre"><CodeLine text={line} tokens={colors.lines?.[i]} /></td>
				</tr>
			{/each}
		</tbody>
	</table>
	{#if colors.note}
		<p class="px-2 pt-1 font-sans text-muted-foreground">{colors.note}</p>
	{/if}
</div>
