<script lang="ts">
	// Saving is blocked (SPEC §3.5): keeps the focus until it is answered. Escape and clicks
	// outside do nothing.
	import { AlertDialog } from "bits-ui";
	import { Button } from "$lib/components/ui/button";

	let { message, onAcknowledge }: { message: string; onAcknowledge: () => void } = $props();
</script>

<AlertDialog.Root open={true}>
	<AlertDialog.Portal>
		<AlertDialog.Overlay class="fixed inset-0 z-50 bg-black/50" />
		<AlertDialog.Content
			escapeKeydownBehavior="ignore"
			interactOutsideBehavior="ignore"
			class="fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100dvh_-_2rem)] w-full max-w-lg overflow-y-auto -translate-x-1/2 -translate-y-1/2 flex-col gap-3 rounded-xl bg-background p-6 shadow-lg outline-none"
		>
			<AlertDialog.Title level={2} class="text-lg font-semibold"
				>Saving is blocked</AlertDialog.Title
			>
			<AlertDialog.Description class="flex flex-col gap-3">
				<p>{message}</p>
				<p class="text-sm text-muted-foreground">
					If you continue, your changes stay in this tab only until the file can be read again.
				</p>
			</AlertDialog.Description>
			<Button class="w-fit" onclick={onAcknowledge}>Continue in this tab</Button>
		</AlertDialog.Content>
	</AlertDialog.Portal>
</AlertDialog.Root>
