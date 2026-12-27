<script lang="ts">
	// What can be done with a node of the codebook: every action, so all of it works from the
	// keyboard, and for a group, adding to it (SPEC §5.2).
	import { Button } from "$lib/components/ui/button";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import type { NodeForm, NodeQuestion } from "../dialogs";
	import type { Moving } from "../moving.svelte";

	let {
		node,
		moving,
		onDialog,
	}: {
		node: TreeNode;
		moving: Moving;
		onDialog: (dialog: NodeForm | NodeQuestion) => void;
	} = $props();
</script>

{#if node.kind === "group"}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="ghost" size="icon-xs" aria-label={`Add inside ${node.name}`}
					>+</Button
				>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content>
			<DropdownMenu.Item
				onSelect={() => onDialog({ kind: "create", nodeKind: "code", parent: node.id })}
				>Code…</DropdownMenu.Item
			>
			<DropdownMenu.Item
				onSelect={() => onDialog({ kind: "create", nodeKind: "group", parent: node.id })}
				>Group…</DropdownMenu.Item
			>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{/if}
<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon-xs" aria-label={`Actions for ${node.name}`}
				>⋯</Button
			>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content>
		<DropdownMenu.Item onSelect={() => onDialog({ kind: "edit", id: node.id })}
			>Edit…</DropdownMenu.Item
		>
		<DropdownMenu.Separator />
		<DropdownMenu.Item onSelect={() => moving.step(node, -1)}>Move up</DropdownMenu.Item>
		<DropdownMenu.Item onSelect={() => moving.step(node, 1)}>Move down</DropdownMenu.Item>
		<DropdownMenu.Item onSelect={() => onDialog({ kind: "move", id: node.id })}
			>Move to…</DropdownMenu.Item
		>
		{#if node.kind === "code"}
			<DropdownMenu.Item onSelect={() => onDialog({ kind: "merge", id: node.id })}
				>Merge into…</DropdownMenu.Item
			>
		{/if}
		<DropdownMenu.Separator />
		<DropdownMenu.Item onSelect={() => onDialog({ kind: "delete", id: node.id })}
			>Delete…</DropdownMenu.Item
		>
	</DropdownMenu.Content>
</DropdownMenu.Root>
