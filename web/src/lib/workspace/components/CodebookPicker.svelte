<script lang="ts">
	// Which codebook a screen counts with (SPEC §5.7): codings made with another one are left
	// out, and the screen says how many. Shown only when the project has more than one.
	import { count } from "$lib/text";
	import type { WorkspaceState } from "../state.svelte";

	let { ws, onChange }: { ws: WorkspaceState; onChange?: () => void } = $props();
</script>

{#if ws.offered.length > 1 || ws.info.elsewhere > 0}
	<div class="flex items-center gap-1.5">
		<label for="codebook-picker">Codebook</label>
		<select
			id="codebook-picker"
			class="native-select max-w-60"
			value={ws.info.codebook.id}
			onchange={(e) => {
				const id = e.currentTarget.value;
				ws.app.view(id === ws.info.my_codebook ? null : id);
				onChange?.();
			}}
		>
			{#each ws.offered as book (book.id)}
				<option value={book.id}>
					{book.name}{book.id === ws.info.my_codebook ? " (yours)" : ""}
				</option>
			{/each}
		</select>
		{#if ws.info.elsewhere > 0}
			<span class="text-xs text-muted-foreground" data-testid="elsewhere">
				{count(ws.info.elsewhere, "coding")}
				made with other codebooks not shown
			</span>
		{/if}
	</div>
{/if}
