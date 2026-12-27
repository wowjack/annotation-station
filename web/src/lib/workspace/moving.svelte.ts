/**
 * Moving the nodes of the codebook (SPEC §5.2): one place up or down, or by dragging, onto a
 * group to go into it, or between rows to go there.
 */
import type { TreeNode } from "$lib/core/types/TreeNode";
import type { WorkspaceState } from "./state.svelte";

type Zone = "before" | "into" | "after";

function zone(e: DragEvent, node: TreeNode): Zone {
	const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
	const y = (e.clientY - box.top) / box.height;
	if (node.kind === "group" && y > 0.3 && y < 0.7) return "into";
	return y < 0.5 ? "before" : "after";
}

export class Moving {
	private dragged = $state<string | null>(null);
	private target = $state<{ id: string; zone: Zone } | null>(null);

	constructor(private readonly ws: WorkspaceState) {}

	private siblings(node: TreeNode): TreeNode[] {
		return this.ws.codebook.tree.filter((n) => n.parent === node.parent);
	}

	private move(id: string, parent: string | null, before: string | null): void {
		this.ws.run(() =>
			this.ws.app.execute({
				command: "move_node",
				id,
				parent: parent ?? undefined,
				before: before ?? undefined,
			}),
		);
	}

	step(node: TreeNode, by: -1 | 1): void {
		const list = this.siblings(node);
		const at = list.findIndex((n) => n.id === node.id);
		if (by === -1 && at > 0) this.move(node.id, node.parent, list[at - 1]?.id ?? null);
		if (by === 1 && at < list.length - 1) this.move(node.id, node.parent, list[at + 2]?.id ?? null);
	}

	/** Where in or beside this node what is dragged would go, if it is over it. */
	zoneAt(node: TreeNode): Zone | null {
		return this.target?.id === node.id ? this.target.zone : null;
	}

	start(e: DragEvent, node: TreeNode): void {
		this.dragged = node.id;
		e.dataTransfer?.setData("text/plain", node.id);
	}

	over(e: DragEvent, node: TreeNode): void {
		if (!this.dragged || this.dragged === node.id) return;
		e.preventDefault();
		this.target = { id: node.id, zone: zone(e, node) };
	}

	leave(node: TreeNode): void {
		if (this.target?.id === node.id) this.target = null;
	}

	end(): void {
		this.dragged = null;
		this.target = null;
	}

	drop(e: DragEvent, node: TreeNode): void {
		e.preventDefault();
		const id = this.dragged;
		const at = this.target;
		this.end();
		if (!id || !at || id === node.id) return;
		if (at.zone === "into") this.move(id, node.id, null);
		else if (at.zone === "before") this.move(id, node.parent, node.id);
		else {
			const list = this.siblings(node).filter((n) => n.id !== id);
			const next = list[list.findIndex((n) => n.id === node.id) + 1];
			this.move(id, node.parent, next?.id ?? null);
		}
	}
}
