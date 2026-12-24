<script lang="ts">
	// A code as a chip: always its name, so color is never the only cue (web/ARCHITECTURE.md §11).
	import { textOn } from "$lib/palette";

	let {
		name,
		color,
		inline = false,
	}: {
		name: string;
		color: string | null;
		/** In running text: the size of the text around it. */
		inline?: boolean;
	} = $props();
</script>

<span
	class={[
		"inline-flex max-w-full items-center rounded-full border",
		inline ? "px-1.5 align-baseline text-[0.85em] leading-snug" : "px-2 py-0.5 text-xs",
	]}
	style:background-color={color ?? "var(--muted)"}
	style:color={color ? textOn(color) : "var(--foreground)"}
	data-testid={inline ? "code-reference" : "chip"}
>
	<span class="truncate">{name}</span>
</span>
