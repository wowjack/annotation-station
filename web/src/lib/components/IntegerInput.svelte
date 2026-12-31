<script lang="ts">
	// A field for a whole number. While somebody writes in it, it has what they typed, also if that is
	// nothing or no whole number yet. Once they leave it, it shows what counts.
	import type { HTMLInputAttributes } from "svelte/elements";
	import { Input } from "$lib/components/ui/input";

	let {
		value,
		onvalue,
		...rest
	}: Pick<HTMLInputAttributes, "id" | "class" | "min" | "max"> & {
		value: number | null;
		/** Called with what was typed; `undefined` if that is no whole number. */
		onvalue: (value: number | undefined) => void;
	} = $props();

	let typed = $state<string | null>(null);
</script>

<Input
	type="number"
	value={typed ?? value ?? ""}
	oninput={(e) => {
		typed = e.currentTarget.value;
		const n = e.currentTarget.valueAsNumber;
		onvalue(Number.isInteger(n) ? n : undefined);
	}}
	onblur={() => (typed = null)}
	{...rest}
/>
