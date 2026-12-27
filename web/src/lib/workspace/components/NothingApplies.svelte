<script lang="ts">
	// "Nothing applies" (SPEC §4.3), above the codes and drawn like one of them: saying that I
	// looked at the unit and no code fits.
	import { pale, solid } from "../colors";
	import { CONSENSUS, type WorkspaceState } from "../state.svelte";
	import SideBySideCells from "./SideBySideCells.svelte";

	let { ws }: { ws: WorkspaceState } = $props();

	const me = $derived(ws.app.coderId);
	const state = $derived(ws.nothing());
	const also = $derived(
		ws.nothingBy.filter((c) => c !== me && c !== CONSENSUS).map((c) => ws.nameOf(c)),
	);
	const counts = $derived(
		Object.entries(ws.codebook.nothing_applies)
			.map(([c, k]) => `${ws.nameOf(c)}: ${k}`)
			.join(", ") || "Not used yet",
	);
	const fill = $derived.by(() => {
		if (state === "all") return solid(null);
		return state === "some" || also.length > 0 ? pale(null) : undefined;
	});
	const SAYS = { all: " (applied)", some: " (on some)", none: "", coded: "" };
</script>

<div
	class={["flex items-center gap-1 rounded-md py-px pl-1", ws.sideBySide && "min-w-max"]}
	data-testid="nothing"
	data-mine={state}
>
	<div
		class={[
			"flex flex-1 items-center gap-1.5 rounded-md px-1 py-px",
			ws.sideBySide ? "w-0" : "min-w-0",
			fill ? "hover:brightness-95" : "hover:bg-accent",
		]}
		style={fill}
		style:min-width={ws.sideBySide ? "8.75rem" : undefined}
	>
		<span class="size-3 shrink-0 rounded-full border border-dashed" aria-hidden="true"></span>
		<button
			type="button"
			class={[
				"min-w-0 flex-1 truncate text-left text-sm",
				state === "coded" && "text-muted-foreground",
			]}
			disabled={!ws.codebook.mine}
			aria-disabled={state === "coded"}
			title={state === "coded"
				? "Only where there are no codes of yours"
				: "You looked at the unit and no code fits: it then counts as coded"}
			aria-label={`Nothing applies${SAYS[state]}${also.length > 0 ? ` (by ${also.join(", ")})` : ""}`}
			onclick={() => ws.toggleNothing()}
		>
			Nothing applies
		</button>
		{#if also.length > 0 && !ws.sideBySide}
			<span class="max-w-24 shrink-0 truncate text-xs" aria-hidden="true" title={also.join(", ")}
				>{also.join(", ")}</span
			>
		{/if}
		{#if state === "some" || (state === "all" && !ws.sideBySide)}
			<span class="text-xs" aria-hidden="true">{state === "all" ? "✓" : "–"}</span>
		{/if}
		<span
			class={["text-xs tabular-nums", !fill && "text-muted-foreground"]}
			title={counts}
			data-testid="count"
			>{ws.codebook.nothing_applies[me] ?? 0}</span
		>
	</div>
	{#if ws.sideBySide}
		<SideBySideCells {ws} who={ws.nothingBy} color={null} />
	{/if}
</div>
