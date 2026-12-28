<script lang="ts">
	// The kinds of changes, each with how many there are (SPEC §3.9).
	import type { MergeFilter } from "$lib/core/types/MergeFilter";
	import type { Review } from "./review.svelte";
	import { SECTIONS } from "./words";

	let { review }: { review: Review } = $props();

	interface Kind {
		label: string;
		show: MergeFilter["show"];
		section: MergeFilter["section"];
		changes: number;
		/** Those that still have to be decided, if it is said here. */
		open?: number;
		within?: boolean;
	}

	const kinds = $derived.by((): Kind[] => {
		const { all, sections, unlike_mine } = review.overview;
		const out: Kind[] = [];
		if (all.ask > 0)
			out.push({
				label: "To decide",
				show: "to_decide",
				section: null,
				changes: all.ask,
				open: all.open,
			});
		out.push({ label: "Everything", show: "everything", section: null, changes: all.changes });
		for (const { section, counted } of sections) {
			const { changes } = counted;
			out.push({ label: SECTIONS[section], show: "everything", section, changes, within: true });
			if (section === "codings" && unlike_mine > 0)
				out.push({
					label: "Unlike mine",
					show: "unlike_mine",
					section: null,
					changes: unlike_mine,
					within: true,
				});
		}
		out.push({ label: "Left out", show: "left_out", section: null, changes: all.left_out });
		return out;
	});
	/** Those one goes through the changes with. */
	const KEYS = [
		["↓ ↑", "next, previous"],
		["t", "take in"],
		["l", "leave out"],
		["u", "next to decide"],
		["n", "write a note"],
		["Esc", "back to the list"],
	];
	const authors = $derived(review.overview.coders.filter((c) => c.changes > 0));
	const isShown = (kind: Kind) =>
		kind.show === review.filter.show && kind.section === review.filter.section;
</script>

<nav class="flex w-44 shrink-0 flex-col gap-3 overflow-y-auto border-r p-2" aria-label="Changes">
	<ul class="flex flex-col gap-0.5">
		{#each kinds as kind (kind.label)}
			<li>
				<button
					type="button"
					class={[
						"flex w-full items-baseline justify-between gap-2 rounded-md px-2 py-1 text-left text-sm hover:bg-muted aria-[current=true]:bg-secondary aria-[current=true]:font-medium",
						kind.within && "pl-5",
					]}
					aria-current={isShown(kind)}
					onclick={() =>
						review.show({ show: kind.show, section: kind.section, by: review.filter.by })}
				>
					<span>{kind.label}</span>
					<span
						class={["text-xs tabular-nums", kind.open ? "text-warning" : "text-muted-foreground"]}
						>{kind.open === undefined
							? kind.changes
							: `${kind.changes - kind.open} of ${kind.changes}`}</span
					>
				</button>
			</li>
		{/each}
	</ul>
	{#if authors.length > 1}
		<div class="flex flex-col gap-1 px-2 text-sm">
			<label for="merge-by" class="text-xs text-muted-foreground">Made by</label>
			<select
				id="merge-by"
				class="native-select w-full"
				value={review.filter.by ?? ""}
				onchange={(e) => review.show({ ...review.filter, by: e.currentTarget.value || null })}
			>
				<option value="">Everybody</option>
				{#each authors as author (author.id)}
					<option value={author.id}>
						{author.id === review.coders.me ? "You" : author.name}
						({author.changes})
					</option>
				{/each}
			</select>
		</div>
	{/if}
	<dl class="mt-auto grid grid-cols-[auto_1fr] gap-x-2 px-2 text-xs text-muted-foreground">
		{#each KEYS as [ key, does ] (key)}
			<dt><kbd class="font-sans font-medium">{key}</kbd></dt>
			<dd>{does}</dd>
		{/each}
	</dl>
</nav>
