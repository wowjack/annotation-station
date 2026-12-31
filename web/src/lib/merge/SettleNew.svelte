<script lang="ts">
	// A new code or group (SPEC §3.8): it can be one of its own, the same as one of mine, or be
	// left out. If it is the same but described differently, one of the descriptions is chosen.
	import Marked from "$lib/components/Marked.svelte";
	import type { Candidate, ChangeView, IncomingChoice } from "$lib/core/types";
	import { count } from "$lib/text";
	import Change from "./Change.svelte";
	import NodeChip from "./NodeChip.svelte";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import Way from "./Way.svelte";
	import { ifLeftOut, kind, whose } from "./words";

	let { review, view, candidates }: { review: Review; view: ChangeView; candidates: Candidate[] } =
		$props();

	const about = $derived(view.change);
	const fate = $derived(view.fate);
	const what = $derived(kind(about).toLowerCase());
	/**
	 * One is to be chosen, though none is yet: since when, counted in decisions. The next one ends
	 * that, also if it is made by a key or for the whole list.
	 */
	let since = $state<number | null>(null);
	const choosing = $derived(since === review.decided);
	const theirs = $derived(view.theirs?.value === "new_node" ? view.theirs.description : "");

	/** The one of mine that it is the same as, also while the description is not chosen yet. */
	const twin = $derived.by(() => {
		if (fate.fate === "same") return fate.node;
		return fate.fate === "open" && view.why?.why === "other_description" ? view.why.node : null;
	});
	const mine = $derived(candidates.find((c) => c.node.id === twin) ?? null);
	const differ = $derived(
		mine !== null && mine.description !== "" && theirs !== "" && mine.description !== theirs,
	);
	const description = $derived(fate.fate === "same" ? fate.description : null);

	const likely = $derived(candidates.filter((c) => c.alike !== null));
	const others = $derived(candidates.filter((c) => c.alike === null));

	function named({ node, place, alike }: Candidate): string {
		const where = place.length > 0 ? ` (in ${place.join(" › ")})` : "";
		if (alike === null) return `${node.name}${where}`;
		const why =
			alike.alike === "name"
				? "called alike"
				: `on ${alike.both} of the same ${count(alike.either, "unit")}`;
		return `${node.name}${where}: ${why}`;
	}

	const decide = (choice: IncomingChoice) => review.decide(about, choice);

	/** If there is an obvious one, that; otherwise it has to be chosen. */
	function same() {
		const named = view.why?.why === "same_name" ? view.why.nodes[0] : undefined;
		const node = twin ?? named ?? likely[0]?.node.id;
		if (node) decide({ choice: "same_as", node });
		else since = review.decided;
	}
</script>

<Change {review} {view}>
	{#if view.theirs}
		<div class="flex flex-col">
			<span class="text-xs text-muted-foreground">In the file</span>
			<Value {about} value={view.theirs} />
		</div>
	{/if}
	{#if candidates.length > 0}
		<Way
			{about}
			value="same_as"
			label="The same as one of yours"
			note={`They become one ${what}, with the codings of both.`}
			chosen={twin !== null || choosing}
			onChoose={same}
		>
			{#if twin !== null || choosing}
				<select
					class="native-select max-w-full"
					aria-label={`The ${what} of yours that it is the same as`}
					value={twin ?? ""}
					onchange={(e) => decide({ choice: "same_as", node: e.currentTarget.value })}
				>
					{#if twin === null}
						<option value="" disabled>Choose a {what}</option>
					{/if}
					{#if likely.length > 0}
						<optgroup label="Likely">
							{#each likely as candidate (candidate.node.id)}
								<option value={candidate.node.id}>{named(candidate)}</option>
							{/each}
						</optgroup>
					{/if}
					<optgroup label={likely.length > 0 ? "Others" : "Yours"}>
						{#each others as candidate (candidate.node.id)}
							<option value={candidate.node.id}>{named(candidate)}</option>
						{/each}
					</optgroup>
				</select>
			{/if}
			{#if mine}
				<p class="flex flex-wrap items-center gap-1.5">
					<NodeChip node={mine.node} />
					<span class="text-muted-foreground">Its name, color and place stay.</span>
				</p>
			{/if}
			{#if mine && differ}
				<fieldset class="flex flex-col gap-1.5" data-testid="descriptions">
					<legend class={["mb-1", fate.fate === "open" && "text-warning"]}>
						Which description?
					</legend>
					{#each [{ label: "Yours", text: mine.description, other: theirs }, { label: whose(view, review.coders), text: theirs, other: mine.description }] as side (side.label)}
						<label class="flex items-start gap-2">
							<input
								type="radio"
								class="mt-0.5"
								name={`${JSON.stringify(about)} description`}
								checked={description === side.text}
								onchange={() => twin && decide({ choice: "same_as", node: twin, description: side.text })}
							>
							<span class="min-w-0"
								><span class="text-xs text-muted-foreground">{side.label}</span><br>
								<Marked text={side.text} other={side.other} /></span
							>
						</label>
					{/each}
				</fieldset>
			{/if}
		</Way>
	{/if}
	<Way
		{about}
		value="separate"
		label={candidates.length > 0 ? `Take in as a ${what} of its own` : "Take in"}
		chosen={fate.fate === "take" && !choosing}
		onChoose={() => decide({ choice: "separate" })}
	/>
	<Way
		{about}
		value="leave"
		label="Leave out"
		note={ifLeftOut(view, review.coders)}
		chosen={fate.fate === "leave" && !choosing}
		onChoose={() => decide({ choice: "leave" })}
	/>
</Change>
