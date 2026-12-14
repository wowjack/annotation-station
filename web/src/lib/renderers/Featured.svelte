<script lang="ts">
	// The `featured` renderer: the text of the field that matters most, larger, in a box of its
	// own that sets it off from the card. Inside a table cell it stays the cell's size.
	import type { RendererProps } from "./registry";
	import Text from "./Text.svelte";

	let props: RendererProps = $props();
</script>

<div
	class="rounded-lg border border-l-4 border-l-primary bg-background px-5 py-4 text-lg leading-relaxed text-foreground in-data-[slot=table-cell]:px-2 in-data-[slot=table-cell]:py-1 in-data-[slot=table-cell]:text-sm in-data-[slot=table-cell]:leading-normal"
	data-testid="featured"
>
	<Text {...props} />
</div>
