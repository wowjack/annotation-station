<script lang="ts">
	// Which codebook a screen counts with (SPEC §5.7): codings made with another one are left
	// out, and the screen says how many. Shown only when the project has more than one.
	import type { WorkspaceState } from "../state.svelte";

	let { ws, onChange }: { ws: WorkspaceState; onChange?: () => void } = $props();

	const count = (n: number, one: string) => `${n} ${n === 1 ? one : `${one}s`}`;
</script>

{#if ws.books.length > 1}
	<div class="flex items-center gap-1.5">
		<label for="codebook-picker">Codebook</label>
		<select
			id="codebook-picker"
			class="h-8 max-w-60 rounded-lg border border-input bg-transparent px-2 text-sm"
			value={ws.info.codebook.id}
			onchange={(e) => {
				const id = e.currentTarget.value;
				ws.app.view(id === ws.info.my_codebook ? null : id);
				onChange?.();
			}}
		>
			{#each ws.books.filter((b) => !b.unknown) as book (book.id)}
				<option value={book.id}>
					{book.name}{book.id === ws.info.my_codebook ? " (yours)" : ""}
				</option>
			{/each}
		</select>
		{#if ws.info.left_out > 0}
			<span class="text-xs text-muted-foreground" data-testid="left-out">
				{count(ws.info.left_out, "coding")}
				made with other codebooks left out
			</span>
		{/if}
	</div>
{/if}
