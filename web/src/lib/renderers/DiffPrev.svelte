<script lang="ts">
	// The `diff-prev` renderer (SPEC §6.4): what changed in this field since the previous
	// unit of the same group, as a unified line diff. Added and removed lines are marked by
	// a `+`/`−` gutter as well as by color. The first unit of a group is shown whole.
	import { messageOf } from "$lib/errors";
	import Code from "./Code.svelte";
	import CodeLine from "./CodeLine.svelte";
	import { Highlight } from "./highlight.svelte";
	import type { Language } from "./languages";
	import type { RendererProps } from "./registry";

	let props: RendererProps = $props();

	const language = $derived(props.options.language as Language);
	const old = $derived(props.prev ? (props.prev.fields[props.field] ?? "") : null);
	const diff = $derived.by(() => {
		if (old === null) return { lines: null, error: null };
		try {
			return { lines: props.core.diffLines(old, props.value), error: null };
		} catch (e) {
			return { lines: null, error: messageOf(e) };
		}
	});
	const added = $derived(diff.lines?.filter((l) => l.tag === "insert").length ?? 0);
	const removed = $derived(diff.lines?.filter((l) => l.tag === "delete").length ?? 0);
	// Without a diff, `Code` colors the value itself.
	const newColors = new Highlight(() => ({ code: diff.lines ? props.value : "", language }));
	const oldColors = new Highlight(() => ({ code: (diff.lines && old) ?? "", language }));
	// Faint in the light theme, so that comments stay readable on them (WCAG AA).
	const rowClass = {
		equal: "",
		insert: "bg-green-500/10 dark:bg-green-500/15",
		delete: "bg-red-500/8 dark:bg-red-500/15",
	};
	const mark = { equal: " ", insert: "+", delete: "−" };
</script>

{#if old === null}
	<Code {...props} note="First in its group: shown whole." />
{:else if diff.error !== null}
	<Code {...props} note={`Not compared with the previous unit: ${diff.error}`} />
{:else if diff.lines}
	<div
		class="overflow-x-auto rounded-md border bg-code py-1 font-mono text-xs"
		data-testid="diff"
		data-colored={newColors.lines !== null}
	>
		<p class="px-2 pb-1 font-sans text-muted-foreground" data-testid="diff-summary">
			{added === 0 && removed === 0
				? "No change since the previous unit."
				: `${added} added, ${removed} removed since the previous unit.`}
		</p>
		<table class="min-w-full border-collapse">
			<tbody>
				{#each diff.lines as line, i (i)}
					<tr class={rowClass[line.tag]} data-testid="diff-line" data-tag={line.tag}>
						<td
							class="px-1 text-right align-top text-muted-foreground select-none"
							aria-hidden="true"
						>
							{line.old_line ?? ""}
						</td>
						<td
							class="px-1 text-right align-top text-muted-foreground select-none"
							aria-hidden="true"
						>
							{line.new_line ?? ""}
						</td>
						<td class="px-1 align-top select-none" data-testid="diff-mark">{mark[line.tag]}</td>
						<td class="pr-2 whitespace-pre" data-testid="diff-text">
							<CodeLine
								text={line.text}
								tokens={line.tag === "delete"
									? oldColors.lines?.[(line.old_line ?? 0) - 1]
									: newColors.lines?.[(line.new_line ?? 0) - 1]}
							/>
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
		{#if newColors.note}
			<p class="px-2 pt-1 font-sans text-muted-foreground">{newColors.note}</p>
		{:else if oldColors.note}
			<p class="px-2 pt-1 font-sans text-muted-foreground">Previous unit: {oldColors.note}</p>
		{/if}
	</div>
{/if}
