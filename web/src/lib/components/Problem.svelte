<script lang="ts">
	// Says that something did not work, if it did not.
	import * as Alert from "$lib/components/ui/alert";

	let { text, ...rest }: { text: string | null | undefined; "data-testid"?: string } = $props();
</script>

{#if text}
	<Alert.Root variant="destructive" {...rest}>
		<Alert.Description>{text}</Alert.Description>
	</Alert.Root>
{/if}
