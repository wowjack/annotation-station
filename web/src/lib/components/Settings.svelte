<script lang="ts">
	// How the app looks in this browser: light or dark, four theme colors and an accent
	// (SPEC §4.10). Every choice counts at once and is remembered.
	import SettingsIcon from "@lucide/svelte/icons/settings";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Colors } from "$lib/palette";
	import {
		ACCENTS,
		type Appearance,
		chooseAppearance,
		chooseColors,
		currentAppearance,
		currentColors,
		fourColors,
		THEMES,
	} from "$lib/theme";

	let shown = $state(false);
	let appearance = $state<Appearance>("system");
	let colors = $state.raw<Colors>(currentColors());
	/** The theme's colors as typed, which may not be four colors yet. */
	let typed = $state("");
	const unfinished = $derived(fourColors(typed) === null);

	function show() {
		// Another tab may have changed them.
		appearance = currentAppearance();
		colors = currentColors();
		typed = colors.theme.join(" ");
		shown = true;
	}

	function choose(change: Partial<Colors>) {
		colors = { ...colors, ...change };
		chooseColors(colors);
	}

	function chooseTheme(theme: Colors["theme"]) {
		typed = theme.join(" ");
		choose({ theme });
	}

	const same = (a: string[], b: string[]) => a.join() === b.join();
</script>

<Button variant="ghost" size="icon-sm" aria-label="Settings" title="Settings" onclick={show}>
	<SettingsIcon />
</Button>

<Dialog.Root bind:open={shown}>
	<Dialog.Content class="sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>Settings</Dialog.Title>
			<Dialog.Description>For you, in this browser; not part of any project.</Dialog.Description>
		</Dialog.Header>

		<div class="flex flex-col gap-1.5">
			<Label for="appearance">Appearance</Label>
			<select
				id="appearance"
				class="h-8 w-fit rounded-lg border border-input bg-background px-2.5 text-sm"
				value={appearance}
				onchange={(e) => {
					appearance = e.currentTarget.value as Appearance;
					chooseAppearance(appearance);
				}}
			>
				<option value="system">Same as system</option>
				<option value="light">Light</option>
				<option value="dark">Dark</option>
			</select>
		</div>

		<fieldset class="flex flex-col gap-1.5">
			<legend class="mb-1.5 text-sm font-medium">Theme</legend>
			<div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
				{#each THEMES as theme (theme.name)}
					{@const on = same(theme.colors, colors.theme)}
					<button
						type="button"
						class="flex flex-col gap-1.5 rounded-lg border p-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring {on
							? 'border-primary ring-1 ring-primary'
							: ''}"
						aria-pressed={on}
						onclick={() => chooseTheme(theme.colors)}
					>
						<span class="flex h-6 w-full overflow-hidden rounded-md border" aria-hidden="true">
							{#each theme.colors as color (color)}
								<span class="flex-1" style:background-color={color}></span>
							{/each}
						</span>
						{theme.name}
					</button>
				{/each}
			</div>
			<Label class="mt-1.5" for="theme-colors">Or any four colors</Label>
			<Input
				id="theme-colors"
				class="font-mono"
				spellcheck={false}
				autocomplete="off"
				aria-invalid={unfinished}
				aria-describedby="theme-colors-hint"
				bind:value={typed}
				oninput={() => {
					const theme = fourColors(typed);
					if (theme) choose({ theme });
				}}
			/>
			<p id="theme-colors-hint" class="text-xs text-muted-foreground">
				{unfinished
					? "Four colors are needed, such as #222831 #393e46 #948979 #dfd0b8."
					: "In any order. Where text would be hard to read, a color is adjusted."}
			</p>
		</fieldset>

		<fieldset class="flex flex-col gap-1.5">
			<legend class="mb-1.5 text-sm font-medium">Accent</legend>
			<div class="flex flex-wrap items-center gap-2.5">
				{#each ACCENTS as accent (accent.name)}
					{@const on = accent.color === colors.accent}
					<button
						type="button"
						class="size-7 rounded-full border outline-none focus-visible:ring-3 focus-visible:ring-ring {on
							? 'ring-2 ring-foreground ring-offset-2 ring-offset-popover'
							: ''}"
						style:background-color={accent.color}
						aria-pressed={on}
						aria-label={accent.name}
						title={accent.name}
						onclick={() => choose({ accent: accent.color })}
					></button>
				{/each}
				<label class="flex items-center gap-2 text-sm">
					<input
						type="color"
						class="h-7 w-10 cursor-pointer rounded border border-input bg-transparent p-0.5"
						value={colors.accent}
						oninput={(e) => choose({ accent: e.currentTarget.value.toLowerCase() })}
					>
					Any color
				</label>
			</div>
		</fieldset>

		<div><Button onclick={() => (shown = false)}>Done</Button></div>
	</Dialog.Content>
</Dialog.Root>
