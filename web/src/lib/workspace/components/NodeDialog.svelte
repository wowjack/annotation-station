<script lang="ts">
	// Create or edit a group or code in a side sheet: name, description, color (SPEC §5.2).
	import { untrack } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import * as Sheet from "$lib/components/ui/sheet";
	import { Textarea } from "$lib/components/ui/textarea";
	import type { NodeForm } from "../dialogs";
	import type { WorkspaceState } from "../state.svelte";
	import Refusal from "./Refusal.svelte";

	let { ws, mode, onClose }: { ws: WorkspaceState; mode: NodeForm; onClose: () => void } = $props();

	const node = $derived(mode.kind === "edit" ? ws.nodes.get(mode.id) : undefined);
	// The form starts from the node as it is when the sheet opens. Only what the coder changes is sent.
	const start = untrack(() => ({
		name: node?.name ?? "",
		description: node?.description ?? "",
		/** `null` = inherit; `undefined` = whatever a new node gets by itself. */
		color: node ? node.own_color : (undefined as string | null | undefined),
	}));
	let name = $state(start.name);
	let description = $state(start.description);
	let color = $state(start.color);
	let custom = $state("");
	const isColor = (text: string) => /^#[0-9a-f]{6}$/i.test(text.trim());
	/** What a node gets without a color of its own; a new one at the top level gets one. */
	const plain = $derived(mode.kind === "create" ? undefined : null);
	const plainly = $derived(
		mode.kind === "create" && mode.parent === null ? "Next unused" : "Inherit",
	);

	function pick(chosen: string | null | undefined) {
		color = chosen;
		custom = "";
	}

	const title = $derived(
		mode.kind === "create"
			? `New ${mode.nodeKind}`
			: `Edit ${node?.kind ?? "node"} "${node?.name ?? ""}"`,
	);

	const badColor = $derived(custom.trim() !== "" && !isColor(custom));
	const ready = $derived(name.trim() !== "" && !badColor);

	function save() {
		if (!ready) return;
		const text = name.trim();
		const done =
			mode.kind === "create"
				? ws.execute({
						command: "create_node",
						kind: mode.nodeKind,
						name: text,
						parent: mode.parent ?? undefined,
						color: color ?? undefined,
						description: description || undefined,
					})
				: ws.execute({
						command: "edit_node",
						id: mode.id,
						name: text !== start.name ? text : undefined,
						description: description !== start.description ? description : undefined,
						color: color !== start.color ? color : undefined,
					});
		if (done) onClose();
	}
</script>

<Sheet.Root open={true} onOpenChange={(open) => !open && onClose()}>
	<Sheet.Content side="right" class="w-full overflow-y-auto sm:max-w-md">
		<Sheet.Header><Sheet.Title>{title}</Sheet.Title></Sheet.Header>
		<form
			class="flex flex-col gap-4 px-4 pb-4"
			onsubmit={(e) => {
				e.preventDefault();
				save();
			}}
		>
			<div class="flex flex-col gap-1.5">
				<Label for="node-name">Name</Label>
				<Input id="node-name" bind:value={name} maxlength={200} />
			</div>
			<div class="flex flex-col gap-1.5">
				<Label for="node-description">Description</Label>
				<Textarea
					id="node-description"
					bind:value={description}
					rows={3}
					maxlength={10000}
					onkeydown={(e) => {
						if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
							e.preventDefault();
							save();
						}
					}}
				/>
			</div>
			<fieldset class="flex flex-col gap-1.5">
				<legend class="text-sm font-medium">Color</legend>
				<div class="flex flex-wrap items-center gap-1.5">
					<button
						type="button"
						class="rounded-md border px-2 py-1 text-xs {color === plain ? 'ring-2 ring-ring' : ''}"
						aria-pressed={color === plain}
						onclick={() => pick(plain)}
					>
						{plainly}
					</button>
					{#each ws.codebook.palette as swatch (swatch)}
						<button
							type="button"
							class="size-6 rounded-full border {color === swatch ? 'ring-2 ring-ring ring-offset-1' : ''}"
							style:background-color={swatch}
							aria-label={`Color ${swatch}`}
							aria-pressed={color === swatch}
							onclick={() => pick(swatch)}
						></button>
					{/each}
					<Input
						class="h-7 w-28 text-xs"
						aria-label="Other color (#rrggbb)"
						placeholder="#rrggbb"
						aria-invalid={badColor}
						bind:value={custom}
						oninput={() => {
							if (isColor(custom)) color = custom.trim().toLowerCase();
						}}
					/>
				</div>
				{#if badColor}
					<p class="text-xs text-warning" role="status">
						Write the color as #rrggbb, such as #1f77b4.
					</p>
				{:else if mode.kind === "create" && color === undefined}
					<p class="text-xs text-muted-foreground">
						{mode.parent ? "Inherits its group's color." : "Gets the next unused color."}
					</p>
				{/if}
			</fieldset>
			<Refusal {ws} />
			<div class="flex gap-2">
				<Button type="submit" disabled={!ready}
					>{mode.kind === "create" ? "Create" : "Save"}</Button
				>
				<Button type="button" variant="ghost" onclick={onClose}>Cancel</Button>
			</div>
		</form>
	</Sheet.Content>
</Sheet.Root>
