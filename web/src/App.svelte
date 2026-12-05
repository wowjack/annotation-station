<script lang="ts">
	import { Badge } from "$lib/components/ui/badge";
	import { coreVersion } from "$lib/core";

	const version = coreVersion();
</script>

<main class="mx-auto flex min-h-screen max-w-xl flex-col items-center justify-center gap-3 p-8">
	<h1 class="text-2xl font-semibold">Annotation Station</h1>
	<p class="flex items-center gap-2 text-sm text-muted-foreground">
		Core version <Badge variant="secondary" data-testid="core-version">{version}</Badge>
	</p>
</main>
