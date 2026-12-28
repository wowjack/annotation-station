<script lang="ts">
	import Marked from "$lib/components/Marked.svelte";
	// A new code or group (SPEC §3.8): it can be one of its own, the same as one of mine, or be
	// left out. If it is the same but described differently, one of the descriptions is chosen.
	import type { Candidate } from "$lib/core/types/Candidate";
	import type { ChangeView } from "$lib/core/types/ChangeView";
	import type { IncomingChoice } from "$lib/core/types/IncomingChoice";
	import { count } from "$lib/text";
	import Change from "./Change.svelte";
	import NodeChip from "./NodeChip.svelte";
	import type { Review } from "./review.svelte";
	import Value from "./Value.svelte";
	import { ifLeftOut, kind, whose } from "./words";

	let { review, view, candidates }: { review: Review; view: ChangeView; candidates: Candidate[] } =
		$props();

	const about = $derived(view.change);
	const fate = $derived(view.fate);
	const name = $derived(JSON.stringify(about));
	const what = $derived(kind(about).toLowerCase());
	/** One is to be chosen, though none is yet. */
	let choosing = $state(false);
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

	function decide(choice: IncomingChoice) {
		choosing = false;
		review.decide(about, choice);
	}

	/** If there is an obvious one, that; otherwise it has to be chosen. */
	function same() {
		const named = view.why?.why === "same_name" ? view.why.nodes[0] : undefined;
		const node = twin ?? named ?? likely[0]?.node.id;
		if (node) decide({ choice: "same_as", node });
		else choosing = true;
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
		<div
			class={[
				"flex flex-col gap-2 rounded-lg border px-2.5 py-2",
				(twin !== null || choosing) && "border-primary",
			]}
		>
			<label class="flex items-start gap-2">
				<input
					type="radio"
					class="mt-0.5"
					{name}
					value="same_as"
					checked={twin !== null || choosing}
					onchange={same}
				>
				<span class="flex flex-col gap-0.5">
					<span class="font-medium">The same as one of yours</span>
					<span class="text-muted-foreground"
						>They become one {what}, with the codings of both.</span
					>
				</span>
			</label>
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
								name={`${name} description`}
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
		</div>
	{/if}
	<div
		class={[
			"rounded-lg border px-2.5 py-2",
			fate.fate === "take" && !choosing && "border-primary",
		]}
	>
		<label class="flex items-start gap-2">
			<input
				type="radio"
				class="mt-0.5"
				{name}
				value="separate"
				checked={fate.fate === "take" && !choosing}
				onchange={() => decide({ choice: "separate" })}
			>
			<span class="font-medium"
				>{candidates.length > 0 ? `Take in as a ${what} of its own` : "Take in"}</span
			>
		</label>
	</div>
	<div
		class={[
			"rounded-lg border px-2.5 py-2",
			fate.fate === "leave" && !choosing && "border-primary",
		]}
	>
		<label class="flex items-start gap-2">
			<input
				type="radio"
				class="mt-0.5"
				{name}
				value="leave"
				checked={fate.fate === "leave" && !choosing}
				onchange={() => decide({ choice: "leave" })}
			>
			<span class="flex flex-col gap-0.5">
				<span class="font-medium">Leave out</span>
				<span class="text-muted-foreground">{ifLeftOut(view, review.coders)}</span>
			</span>
		</label>
	</div>
</Change>
