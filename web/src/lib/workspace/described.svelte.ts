/** Which node of the codebook has its description shown, and where its row is (SPEC §5.4). */
import type { TreeNode } from "$lib/core/types/TreeNode";

export class Described {
	at = $state<{ id: string; top: number; left: number } | null>(null);
	private timer: ReturnType<typeof setTimeout> | undefined;

	/** `panel` is what the description stands beside. */
	constructor(private readonly panel: () => HTMLElement | null) {}

	/** Shortly after the pointer rests on a row, so that crossing the list shows nothing. */
	show(node: TreeNode, row: HTMLElement, wait = 150): void {
		this.stay();
		this.timer = setTimeout(() => {
			const left = this.panel()?.getBoundingClientRect().left ?? 0;
			this.at = node.description
				? { id: node.id, top: row.getBoundingClientRect().top, left }
				: null;
		}, wait);
	}

	/** Not at once: the pointer may be on its way to the description. */
	hideSoon(): void {
		this.stay();
		this.timer = setTimeout(() => (this.at = null), 100);
	}

	hide(): void {
		this.stay();
		this.at = null;
	}

	/** Leaves it as it is now, whatever was about to happen. */
	stay(): void {
		clearTimeout(this.timer);
	}
}
