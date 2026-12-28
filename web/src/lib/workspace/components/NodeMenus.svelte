<script lang="ts">
	// What can be done with a node of the codebook: every action, so all of it works from the
	// keyboard, and for a group, adding to it (SPEC §5.2). In a locked codebook that is only to
	// comment on it (§5.8).
	import { Button } from "$lib/components/ui/button";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import type { TreeNode } from "$lib/core/types/TreeNode";
	import type { NodeForm, NodeQuestion } from "../dialogs";
	import type { Moving } from "../moving.svelte";

	let {
		node,
		locked,
		moving,
		onDialog,
		onDiscuss,
	}: {
		node: TreeNode;
		locked: boolean;
		moving: Moving;
		onDialog: (dialog: NodeForm | NodeQuestion) => void;
		/** Opens the comments on it, which takes the focus there. */
		onDiscuss: () => void;
	} = $props();

	/** Chosen from the menu: they are opened once it is closed and would give the focus back. */
	let discussing = false;
</script>

{#if node.kind === "group" && !locked}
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
			<Button
				{...props}
				variant="ghost"
				size="icon-xs"
				aria-label={`Actions for ${node.name}`}
				data-actions
				>⋯</Button
			>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content
		onCloseAutoFocus={(e) => {
			if (!discussing) return;
			e.preventDefault();
			discussing = false;
			onDiscuss();
		}}
	>
		{#if !locked}
			<DropdownMenu.Item onSelect={() => onDialog({ kind: "edit", id: node.id })}
				>Edit…</DropdownMenu.Item
			>
		{/if}
		<DropdownMenu.Item onSelect={() => (discussing = true)}>Comments…</DropdownMenu.Item>
		{#if !locked}
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => moving.step(node, -1)}>Move up</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => moving.step(node, 1)}>Move down</DropdownMenu.Item>
			<DropdownMenu.Item onSelect={() => onDialog({ kind: "move", id: node.id })}
				>Move to…</DropdownMenu.Item
			>
			<DropdownMenu.Item onSelect={() => onDialog({ kind: "merge", id: node.id })}
				>Merge into…</DropdownMenu.Item
			>
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => onDialog({ kind: "delete", id: node.id })}
				>Delete…</DropdownMenu.Item
			>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
