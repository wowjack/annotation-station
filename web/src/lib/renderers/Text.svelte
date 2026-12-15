<script lang="ts">
	import Rich from "./Rich.svelte";
	// The `text` renderer: whitespace kept, long lines wrapped, codes named as `[[name]]` drawn
	// as chips, search matches marked.
	import type { RendererProps } from "./registry";

	let { value, codes, search }: RendererProps = $props();
</script>

<div class="break-words whitespace-pre-wrap"><Rich text={value} {codes} {search} /></div>
