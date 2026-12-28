<script lang="ts">
	// What one copy says of what a change is about (SPEC §3.9).
	import Flag from "@lucide/svelte/icons/flag";
	import Marked from "$lib/components/Marked.svelte";
	import type { About } from "$lib/core/types/About";
	import type { MergeValue } from "$lib/core/types/MergeValue";
	import NodeChip from "./NodeChip.svelte";
	import { inWords } from "./words";

	let {
		about,
		value,
		other = null,
	}: {
		about: About;
		value: MergeValue;
		/** What the other copy says, to mark what differs. */
		other?: MergeValue | null;
	} = $props();

	/** Of an order, as many codes and groups as fit. */
	const MOST = 60;

	const words = $derived(inWords(about, value));
	/** The texts of the unit that the other copy has otherwise. */
	const fields = $derived.by(() => {
		if (value.value !== "unit" || value.fields === null) return [];
		const theirs = other?.value === "unit" ? other.fields : null;
		if (theirs === null) return [];
		return Object.entries(value.fields)
			.filter(([field, text]) => theirs[field] !== text)
			.map(([field, text]) => ({ field, text, other: theirs[field] ?? "" }));
	});
</script>

{#if words !== null}
	<span class="break-words">{words}</span>
{:else if value.value === "text"}
	{#if value.text === ""}
		<span class="text-muted-foreground italic">Nothing</span>
	{:else}
		<Marked text={value.text} other={other?.value === "text" ? other.text : null} />
	{/if}
{:else if value.value === "comment"}
	{#if value.text === null}
		<span class="text-muted-foreground italic">Not shown</span>
	{:else}
		<Marked text={value.text} other={other?.value === "comment" ? other.text : null} />
	{/if}
{:else if value.value === "color"}
	<span class="inline-flex items-center gap-1.5">
		<span
			class="size-4 rounded-full border"
			style:background-color={value.color ?? "transparent"}
			aria-hidden="true"
		></span>
		{value.color ?? "No color"}
	</span>
{:else if value.value === "node"}
	{#if value.node}
		<NodeChip node={value.node} />
	{:else}
		<span>Not merged into another</span>
	{/if}
{:else if value.value === "nodes"}
	<ol class="flex flex-wrap items-center gap-1">
		{#each value.nodes.slice(0, MOST) as node (node.id)}
			<li class="inline-flex max-w-full"><NodeChip {node} /></li>
		{/each}
		{#if value.nodes.length > MOST}
			<li class="text-muted-foreground">and {value.nodes.length - MOST} more</li>
		{/if}
	</ol>
{:else if value.value === "codes"}
	<span class="inline-flex flex-wrap items-center gap-1">
		{#if value.codes === null}
			<span class="text-muted-foreground italic"
				>{about.about === "consensus" ? "No consensus" : "No codes that count"}</span
			>
		{:else}
			{#each value.codes as node (node.id)}
				<NodeChip {node} />
			{:else}
				<span class="text-xs italic">Nothing applies</span>
			{/each}
		{/if}
		{#if value.flag}
			<span class="inline-flex items-center gap-1 text-xs"
				><Flag class="size-3" aria-hidden="true" />flagged</span
			>
		{/if}
		{#if value.codebook !== null}
			<span class="text-xs text-muted-foreground">with "{value.codebook}"</span>
		{/if}
	</span>
{:else if value.value === "withheld"}
	<span class="text-muted-foreground italic">Withheld until you have coded the unit</span>
{:else if value.value === "unit"}
	{#if value.fields === null}
		<span>It does not count</span>
	{:else}
		{#each fields as { field, text, other } (field)}
			<div>
				<span class="text-xs font-medium text-muted-foreground">{field}</span>
				<div class="max-h-60 overflow-y-auto"><Marked {text} {other} /></div>
			</div>
		{:else}
			<span>It counts</span>
		{/each}
	{/if}
{:else if value.value === "new_node"}
	<span class="flex flex-col gap-1">
		<span class="text-muted-foreground"
			>{value.groups.length > 0 ? `In ${value.groups.join(" › ")}` : "At the top level"}</span
		>
		{#if value.description}
			<span class="break-words whitespace-pre-wrap">{value.description}</span>
		{/if}
	</span>
{/if}
