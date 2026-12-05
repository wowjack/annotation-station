<script lang="ts">
	// The core trapped (web/ARCHITECTURE.md §5.6): nothing more is written.
	let { message }: { message: string } = $props();
</script>

<main class="flex min-h-screen items-center justify-center p-8">
	<div role="alertdialog" aria-labelledby="fatal-title" class="flex max-w-lg flex-col gap-3">
		<h1 id="fatal-title" class="text-xl font-semibold">Annotation Station stopped</h1>
		<p>
			Something went wrong inside the app, so it stopped before it could write anything wrong. Your
			work up to the last "Saved" is safe in your file. Reload the page to continue.
		</p>
		<p class="text-xs text-muted-foreground">{message}</p>
		<button
			type="button"
			class="w-fit rounded-lg border px-3 py-1.5"
			onclick={() => location.reload()}
		>
			Reload
		</button>
	</div>
</main>
