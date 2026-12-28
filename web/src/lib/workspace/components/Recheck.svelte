<script lang="ts">
	// What changed since I coded the current unit, or how many of the selected ones are to
	// re-check, and saying that my codes are still right (SPEC §4.12).
	import Marked from "$lib/components/Marked.svelte";
	import { Button } from "$lib/components/ui/button";
	import { count } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import ChangedCode from "./ChangedCode.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const target = $derived(ws.target());
	const news = $derived(ws.currentUnit?.recheck ?? null);
	const fields = $derived(ws.currentUnit?.fields ?? {});
	const before = $derived(Object.entries(news?.values?.before ?? {}));
	const selected = $derived.by(() => {
		if (target.length < 2 || ws.info.to_recheck === 0) return 0;
		const all = new Set(ws.app.query({ query: "recheck" }).units);
		return target.filter((unit) => all.has(unit)).length;
	});
	const open = $derived(news !== null || selected > 0);
	const right = $derived(ws.saidRight);
</script>

{#if open || right.length > 0}
	<div
		class={["rounded-lg border p-2 text-sm", open && "border-warning"]}
		data-testid="recheck"
		role="status"
	>
		{#if news}
			<p>To re-check: since you last looked at this unit,</p>
			<ul class="my-1 flex max-h-48 flex-col gap-1 overflow-y-auto pl-1">
				{#each news.codes as changed (`${changed.change} ${changed.code}`)}
					<li><ChangedCode {ws} news={changed} /></li>
				{/each}
				{#if news.values}
					<li data-testid="changed-values">
						<span>its text changed, with {ws.sourceOf(news.values.batch)}.</span>
						{#each before as [ field, text ] (field)}
							<div class="pl-1.5 text-muted-foreground">
								<span class="text-xs font-medium">{field} was:</span>
								<Marked {text} other={fields[field] ?? null} />
							</div>
						{/each}
					</li>
				{/if}
			</ul>
		{:else if selected > 0}
			<p class="mb-1">
				{selected === target.length
					? `All ${selected} selected units are`
					: `${selected} of the ${target.length} selected units ${selected === 1 ? "is" : "are"}`}
				to re-check.
			</p>
		{:else}
			<p class="mb-1">
				{right.length === 1
					? "You said that your codes are still right."
					: `You said that your codes on ${count(right.length, "unit")} are still right.`}
			</p>
		{/if}
		<!-- One button for both: the keyboard stays on it. -->
		<Button
			variant="outline"
			size="xs"
			title={open ? "Your codes stand as they are (s)" : undefined}
			onclick={() => (open ? ws.sayRight(target) : ws.takeBackRight())}
			>{open ? "Still right" : "Undo"}</Button
		>
	</div>
{/if}
