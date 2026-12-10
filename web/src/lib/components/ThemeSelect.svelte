<script lang="ts">
	import { chooseTheme, chosenTheme, type Theme } from "$lib/theme";

	let theme = $state(chosenTheme());
</script>

<label class="flex items-center gap-2 text-sm">
	Appearance
	<select
		class="rounded-md border bg-background px-2 py-1"
		value={theme}
		onchange={(e) => {
			theme = e.currentTarget.value as Theme;
			chooseTheme(theme);
		}}
	>
		<option value="system">Same as system</option>
		<option value="light">Light</option>
		<option value="dark">Dark</option>
	</select>
</label>
