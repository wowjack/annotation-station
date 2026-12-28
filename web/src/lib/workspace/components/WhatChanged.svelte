<script lang="ts">
	// Everything that changed since I coded units, with how many of them it is about (SPEC §4.12),
	// and what to do about it: go through them, or say that my codes are all still right.
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { count } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";
	import ChangedCode from "./ChangedCode.svelte";

	let { ws, onClose }: { ws: WorkspaceState; onClose: () => void } = $props();

	const info = $derived(ws.app.query({ query: "recheck" }));
</script>

<Dialog.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content
		class="sm:max-w-lg"
		onCloseAutoFocus={(e) => {
			// With the last unit to re-check, the button that opened this is gone: on to "Undo".
			const undo = document.querySelector<HTMLElement>("[data-testid=recheck] button");
			if (ws.info.to_recheck > 0 || undo === null) return;
			e.preventDefault();
			undo.focus();
		}}
	>
		<Dialog.Header>
			<Dialog.Title>What changed since you coded</Dialog.Title>
			<Dialog.Description>
				{count(info.units.length, "unit")}
				of yours {info.units.length === 1 ? "is" : "are"} to re-check: with what you know now, you
				might code {info.units.length === 1 ? "it" : "them"} otherwise. Only you see this list.
			</Dialog.Description>
		</Dialog.Header>
		<ul
			class="flex max-h-[50vh] flex-col divide-y overflow-y-auto text-sm"
			data-testid="what-changed"
		>
			{#each info.codes as changed (`${changed.change} ${changed.code}`)}
				<li class="flex items-start gap-3 py-1.5">
					<div class="min-w-0 flex-1"><ChangedCode {ws} news={changed} /></div>
					<span class="shrink-0 text-muted-foreground">{count(changed.units, "unit")}</span>
				</li>
			{/each}
			{#if info.values > 0}
				<li class="flex items-start gap-3 py-1.5">
					<span class="flex-1">The text of units changed</span>
					<span class="shrink-0 text-muted-foreground">{count(info.values, "unit")}</span>
				</li>
			{/if}
		</ul>
		<div class="flex flex-wrap gap-2">
			<Button
				onclick={() => {
					ws.goThroughRecheck();
					onClose();
				}}
				>Go through the {info.units.length === 1 ? "unit" : "units"}</Button
			>
			<Button
				variant="outline"
				onclick={() => {
					ws.sayRight(info.units);
					onClose();
				}}
				>All are still right</Button
			>
		</div>
	</Dialog.Content>
</Dialog.Root>
