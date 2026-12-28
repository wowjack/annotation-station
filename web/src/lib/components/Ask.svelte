<script lang="ts">
	// Asks something before it is done.
	import type { Snippet } from "svelte";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";

	let {
		open = true,
		title,
		about,
		yes,
		no = "Cancel",
		dangerous = false,
		disabled = false,
		onYes,
		onClose,
		onCloseAutoFocus,
		children,
	}: {
		open?: boolean;
		title: string;
		/** What will happen. */
		about: Snippet;
		yes: string;
		no?: string;
		/** Something is lost by it. */
		dangerous?: boolean;
		disabled?: boolean;
		onYes: () => void;
		onClose: () => void;
		onCloseAutoFocus?: (e: Event) => void;
		/** What else there is to say or to choose. */
		children?: Snippet;
	} = $props();
</script>

<Dialog.Root {open} onOpenChange={(open) => !open && onClose()}>
	<Dialog.Content {onCloseAutoFocus}>
		<Dialog.Header>
			<Dialog.Title>{title}</Dialog.Title>
			<Dialog.Description>{@render about()}</Dialog.Description>
		</Dialog.Header>
		{@render children?.()}
		<div class="flex flex-wrap gap-2">
			<Button variant={dangerous ? "destructive" : "default"} {disabled} onclick={onYes}
				>{yes}</Button
			>
			<Button variant="ghost" onclick={onClose}>{no}</Button>
		</div>
	</Dialog.Content>
</Dialog.Root>
