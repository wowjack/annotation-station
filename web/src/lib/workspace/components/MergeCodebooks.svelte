<script lang="ts">
	// Merging two codebooks into a new one (SPEC §5.7). What only one side changed comes
	// through by itself; where both changed one thing differently, the reviewer chooses a side
	// or, for a name or description, writes it. Nothing is merged until every choice is made.
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import type { BookInfo } from "$lib/core/types/BookInfo";
	import type { Conflict } from "$lib/core/types/Conflict";
	import type { MergeChoice } from "$lib/core/types/MergeChoice";
	import type { Part } from "$lib/core/types/Part";
	import type { Take } from "$lib/core/types/Take";
	import type { WorkspaceState } from "../state.svelte";

	let {
		ws,
		books,
		onMerged,
	}: {
		ws: WorkspaceState;
		books: BookInfo[];
		/** The new codebook, and whether to code with it now. */
		onMerged: (id: string, name: string, use: boolean) => void;
	} = $props();

	const selectClass = "h-8 max-w-60 rounded-lg border border-input bg-transparent px-2 text-sm";
	const PART: Record<Part, string> = {
		name: "Name",
		description: "Description",
		color: "Color",
		parent: "Place",
		merged_into: "Merged into",
		deleted: "Kept or deleted",
	};
	const count = (n: number, one: string) => `${n} ${n === 1 ? one : `${one}s`}`;

	let first = $state("");
	let second = $state("");
	let name = $state("");
	let use = $state(true);
	/** The choice for each conflict, by node and part. */
	let chosen = $state<Record<string, { take: Take; text: string }>>({});

	const a = $derived(books.find((b) => b.id === first)?.id ?? ws.info.my_codebook);
	const b = $derived(
		books.find((x) => x.id === second && x.id !== a)?.id ?? books.find((x) => x.id !== a)?.id ?? "",
	);
	const nameOf = (id: string) => books.find((x) => x.id === id)?.name ?? id;
	const preview = $derived.by(() => {
		try {
			return { info: ws.app.query({ query: "merge_codebooks", a, b }), error: null };
		} catch (e) {
			return { info: null, error: e instanceof Error ? e.message : String(e) };
		}
	});
	const key = (c: Conflict) => `${c.node}|${c.part}`;
	const choices = $derived(
		(preview.info?.conflicts ?? []).flatMap((c): MergeChoice[] => {
			const choice = chosen[key(c)];
			if (!choice) return [];
			if (choice.take !== "text") return [{ node: c.node, part: c.part, take: choice.take }];
			return [{ node: c.node, part: c.part, take: "text", text: choice.text }];
		}),
	);
	const ready = $derived(
		preview.info !== null &&
			choices.length === preview.info.conflicts.length &&
			choices.every((c) => c.take !== "text" || c.part === "description" || c.text?.trim()) &&
			name.trim() !== "",
	);

	const sides = (c: Conflict): { take: Take; book: string; value: string }[] => [
		{ take: "a", book: a, value: c.a },
		{ take: "b", book: b, value: c.b },
	];

	function choose(c: Conflict, take: Take) {
		chosen[key(c)] = { take, text: chosen[key(c)]?.text ?? (take === "text" ? c.a : "") };
	}

	function merge() {
		const named = name.trim();
		let id = "";
		const ok = ws.run(() => {
			id =
				ws.app.execute({ command: "merge_codebooks", a, b, name: named, choices }).created[0] ?? "";
		});
		if (!ok || !id) return;
		chosen = {};
		name = "";
		onMerged(id, named, use);
	}
</script>

<section class="flex flex-col gap-3" aria-labelledby="merge-title">
	<div class="flex flex-wrap items-center gap-3 text-sm">
		<h2 id="merge-title" class="text-base font-semibold">Merge two codebooks</h2>
		<select
			class={selectClass}
			aria-label="First codebook"
			value={a}
			onchange={(e) => {
				first = e.currentTarget.value;
				chosen = {};
			}}
		>
			{#each books as book (book.id)}
				<option value={book.id}>{book.name}</option>
			{/each}
		</select>
		<span>and</span>
		<select
			class={selectClass}
			aria-label="Second codebook"
			value={b}
			onchange={(e) => {
				second = e.currentTarget.value;
				chosen = {};
			}}
		>
			{#each books.filter((x) => x.id !== a) as book (book.id)}
				<option value={book.id}>{book.name}</option>
			{/each}
		</select>
	</div>
	<p class="text-sm text-muted-foreground">
		The merge is a new codebook; both stay as they are. What only one of them changed since they
		went apart is taken from it.
	</p>
	{#if preview.error}
		<p class="text-sm text-destructive" role="alert">{preview.error}</p>
	{:else if preview.info}
		{@const p = preview.info}
		<p class="text-sm" data-testid="merge-summary">
			{p.nodes} {p.nodes === 1 ? "code or group" : "codes and groups"} in the result. From "{nameOf(a)}":
			{count(p.only_a, "addition")}
			and {count(p.changed_a, "change")}. From "{nameOf(b)}": {count(p.only_b, "addition")}
			and {count(p.changed_b, "change")}.
			{#if p.conflicts.length > 0}
				{count(p.conflicts.length, "difference")}
				to choose:
			{/if}
		</p>
		{#if p.conflicts.length > 0}
			<ul class="flex flex-col gap-3" aria-label="Differences to choose">
				{#each p.conflicts as c (key(c))}
					{@const choice = chosen[key(c)]}
					<li class="rounded-lg border p-2 text-sm" data-testid="conflict">
						<p class="font-medium">
							{c.name_a || c.name_b}{c.name_b && c.name_b !== c.name_a ? ` / ${c.name_b}` : ""}
							<span class="font-normal text-muted-foreground">– {PART[c.part]}</span>
						</p>
						<fieldset class="mt-1 flex flex-col gap-1">
							<legend class="sr-only">{PART[c.part]} of {c.name_a || c.name_b}</legend>
							{#each sides(c) as side (side.take)}
								<label class="flex items-center gap-2">
									<input
										type="radio"
										name={key(c)}
										checked={choice?.take === side.take}
										onchange={() => choose(c, side.take)}
									>
									<span
										><span class="text-muted-foreground">{nameOf(side.book)}:</span>
										{side.value || "(none)"}</span
									>
								</label>
							{/each}
							{#if c.part === "name" || c.part === "description"}
								<label class="flex items-center gap-2">
									<input
										type="radio"
										name={key(c)}
										checked={choice?.take === "text"}
										onchange={() => choose(c, "text")}
									>
									<span class="text-muted-foreground">Write it:</span>
									<Input
										class="h-7 flex-1"
										maxlength={c.part === "name" ? 200 : 10000}
										aria-label={`New ${PART[c.part].toLowerCase()}`}
										disabled={choice?.take !== "text"}
										value={choice?.take === "text" ? choice.text : ""}
										oninput={(e) => (chosen[key(c)] = { take: "text", text: e.currentTarget.value })}
									/>
								</label>
							{/if}
						</fieldset>
					</li>
				{/each}
			</ul>
		{/if}
		<form
			class="flex flex-wrap items-center gap-3 text-sm"
			onsubmit={(e) => {
				e.preventDefault();
				merge();
			}}
		>
			<label for="merge-name">Name of the new codebook</label>
			<Input id="merge-name" class="h-8 w-60" maxlength={200} bind:value={name} />
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={use}>
				Code with it from now on
			</label>
			<Button type="submit" size="sm" disabled={!ready}>Merge</Button>
		</form>
	{/if}
</section>
