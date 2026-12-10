<script lang="ts">
	// The code picker (SPEC §4.3): type to narrow, ↑↓ to choose, Enter toggles the code and
	// keeps the picker open; Esc closes it. What a toggle does is up to whoever opens it:
	// the workspace codes units (`c`), Compare edits a consensus.
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import type { WorkspaceState } from "../state.svelte";
	import CodeChip from "./CodeChip.svelte";

	let {
		ws,
		open = $bindable(),
		description,
		states,
		onToggle,
	}: {
		ws: WorkspaceState;
		open: boolean;
		description: string;
		/** For each code, whether all or some of the units it is for have it. */
		states: Map<string, "all" | "some">;
		onToggle: (code: string) => void;
	} = $props();

	let query = $state("");
	let highlighted = $state(0);

	const codes = $derived(
		ws.codebook.tree.filter(
			(n) => n.kind === "code" && n.name.toLowerCase().includes(query.trim().toLowerCase()),
		),
	);
	const parentName = (id: string | null) => (id ? (ws.nodes.get(id)?.name ?? "") : "");

	$effect(() => {
		if (open) {
			query = "";
			highlighted = 0;
		}
	});

	function keydown(e: KeyboardEvent) {
		if (e.key === "ArrowDown") {
			highlighted = Math.min(codes.length - 1, highlighted + 1);
			e.preventDefault();
		} else if (e.key === "ArrowUp") {
			highlighted = Math.max(0, highlighted - 1);
			e.preventDefault();
		} else if (e.key === "Enter") {
			const code = codes[highlighted];
			if (code) onToggle(code.id);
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
				Enter adds or removes the highlighted code.
			</Dialog.Description>
		</Dialog.Header>
		<Input
			aria-label="Find a code"
			placeholder="Find a code"
			bind:value={query}
			oninput={() => (highlighted = 0)}
			onkeydown={keydown}
		/>
		<ul class="flex max-h-80 flex-col overflow-y-auto" role="listbox" aria-label="Codes">
			{#each codes as code, i (code.id)}
				{@const state = states.get(code.id)}
				<li
					role="option"
					aria-selected={i === highlighted}
					class="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1 {i === highlighted ? 'bg-accent' : ''}"
					onmousemove={() => (highlighted = i)}
					onclick={() => onToggle(code.id)}
					onkeydown={() => {}}
				>
					<span class="w-4 text-center" aria-label={state ?? "none"}
						>{state === "all" ? "✓" : state === "some" ? "–" : ""}</span
					>
					<CodeChip name={code.name} color={code.color} />
					<span class="truncate text-xs text-muted-foreground">{parentName(code.parent)}</span>
				</li>
			{:else}
				<li class="px-2 py-1 text-sm text-muted-foreground">No code matches.</li>
			{/each}
		</ul>
	</Dialog.Content>
</Dialog.Root>
