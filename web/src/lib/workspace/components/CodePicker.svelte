<script lang="ts">
	// The code picker (SPEC §4.3): type to narrow, ↑↓ to choose, Enter toggles the code and
	// keeps the picker open; Esc closes it. "Nothing applies" is the first entry. What a toggle
	// does is up to whoever opens it: the workspace codes units (`c`), Compare edits a consensus.
	import { untrack } from "svelte";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import type { Nothing, WorkspaceState } from "../state.svelte";
	import CodeChip from "./CodeChip.svelte";
	import Refusal from "./Refusal.svelte";

	let {
		ws,
		open = $bindable(),
		description,
		states,
		nothing,
		onToggle,
		onNothing,
	}: {
		ws: WorkspaceState;
		open: boolean;
		description: string;
		/** For each code, whether all or some of the units it is for have it. */
		states: Map<string, "all" | "some">;
		/** Whether nothing applies to them. */
		nothing: Nothing;
		onToggle: (code: string) => void;
		onNothing: () => void;
	} = $props();

	let query = $state("");
	let highlighted = $state(0);
	let list = $state<HTMLElement | null>(null);
	const id = $props.id();

	$effect(() => {
		list?.children[highlighted]?.scrollIntoView({ block: "nearest" });
	});

	const NOTHING = "Nothing applies";
	const found = (name: string) => name.toLowerCase().includes(query.trim().toLowerCase());
	const codes = $derived(ws.codebook.tree.filter((n) => n.kind === "code" && found(n.name)));
	/** What can be chosen, in order; `null` stands for "Nothing applies". */
	const entries = $derived([...(found(NOTHING) ? [null] : []), ...codes]);
	const stateOf = (code: string | undefined) => {
		if (code) return states.get(code);
		return nothing === "all" || nothing === "some" ? nothing : undefined;
	};
	const parentName = (id: string | null) => (id ? (ws.nodes.get(id)?.name ?? "") : "");

	/** Where one starts: on the first code, if there is one. */
	const first = () => (entries[0] === null && entries.length > 1 ? 1 : 0);

	$effect(() => {
		if (open) query = "";
	});
	$effect(() => {
		// Opening it and typing start over.
		void [open, query];
		highlighted = untrack(first);
	});

	function toggle(code: string | undefined) {
		if (code) onToggle(code);
		else if (nothing !== "coded") onNothing();
	}

	function keydown(e: KeyboardEvent) {
		if (e.key === "ArrowDown") {
			highlighted = Math.min(entries.length - 1, highlighted + 1);
			e.preventDefault();
		} else if (e.key === "ArrowUp") {
			highlighted = Math.max(0, highlighted - 1);
			e.preventDefault();
		} else if (e.key === "Enter") {
			const entry = entries[highlighted];
			if (entry !== undefined) toggle(entry?.id);
			e.preventDefault();
		}
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="max-w-md">
		<Dialog.Header>
			<Dialog.Title>Codes</Dialog.Title>
			<Dialog.Description>
				{description}
				Enter adds or removes what is highlighted.
			</Dialog.Description>
		</Dialog.Header>
		<Refusal {ws} {open} />
		<Input
			role="combobox"
			aria-expanded="true"
			aria-controls={`${id}-list`}
			aria-activedescendant={entries.length > 0 ? `${id}-${highlighted}` : undefined}
			aria-autocomplete="list"
			aria-label="Find a code"
			placeholder="Find a code"
			bind:value={query}
			onkeydown={keydown}
		/>
		<ul
			bind:this={list}
			id={`${id}-list`}
			class="flex max-h-80 flex-col overflow-y-auto"
			role="listbox"
			aria-label="Codes"
		>
			{#each entries as code, i (code?.id ?? NOTHING)}
				{@const state = stateOf(code?.id)}
				<li
					id={`${id}-${i}`}
					role="option"
					aria-selected={i === highlighted}
					aria-disabled={!code && nothing === "coded"}
					class="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1 {i === highlighted ? 'bg-accent' : ''}"
					onmousemove={() => (highlighted = i)}
					onclick={() => toggle(code?.id)}
					onkeydown={() => {}}
				>
					<span class="w-4 text-center" aria-label={state ?? "none"}
						>{state === "all" ? "✓" : state === "some" ? "–" : ""}</span
					>
					{#if code}
						<CodeChip name={code.name} color={code.color} />
						<span class="truncate text-xs text-muted-foreground">{parentName(code.parent)}</span>
					{:else}
						<span class={["text-sm", nothing === "coded" && "text-muted-foreground"]}
							>{NOTHING}</span
						>
						{#if nothing === "coded"}
							<span class="truncate text-xs text-muted-foreground">take the codes off first</span>
						{/if}
					{/if}
				</li>
			{:else}
				<li class="px-2 py-1 text-sm text-muted-foreground" role="presentation">
					No code matches.
				</li>
			{/each}
		</ul>
	</Dialog.Content>
</Dialog.Root>
