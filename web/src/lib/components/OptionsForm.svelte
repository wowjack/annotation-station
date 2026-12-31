<script lang="ts">
	// A form for any option specs (web/ARCHITECTURE.md §9): importers and renderers use it.
	import { Checkbox } from "$lib/components/ui/checkbox";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import type { Options } from "$lib/core";
	import type { OptionSpec } from "$lib/core/types";
	import IntegerInput from "./IntegerInput.svelte";

	let {
		specs,
		value = $bindable(),
		idPrefix = "opt",
	}: { specs: OptionSpec[]; value: Options; idPrefix?: string } = $props();

	function set(key: string, v: Options[string] | undefined) {
		const next = { ...value };
		if (v === undefined) delete next[key];
		else next[key] = v;
		value = next;
	}

	function list(key: string, fallback: string[]): string[] {
		const v = value[key];
		return Array.isArray(v) ? v : fallback;
	}

	function toggle(key: string, fallback: string[], choice: string, on: boolean) {
		const current = list(key, fallback).filter((c) => c !== choice);
		set(key, on ? [...current, choice] : current);
	}
</script>

<div class="flex flex-col gap-4">
	{#each specs as spec (spec.key)}
		{@const id = `${idPrefix}-${spec.key}`}
		<div class="flex flex-col gap-1.5">
			{#if spec.kind === "flag"}
				<div class="flex items-center gap-2">
					<Checkbox
						{id}
						checked={typeof value[spec.key] === "boolean" ? (value[spec.key] as boolean) : spec.default}
						onCheckedChange={(on) => set(spec.key, on === true)}
					/>
					<Label for={id}>{spec.label}</Label>
				</div>
			{:else}
				<Label for={spec.kind === "multi_choice" ? undefined : id}>
					{spec.label}
					{#if spec.required}
						<span aria-hidden="true"> *</span>
					{/if}
				</Label>
				{#if spec.kind === "choice"}
					<select
						{id}
						class="native-select w-full px-2.5 outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50"
						value={typeof value[spec.key] === "string" ? value[spec.key] : (spec.default ?? "")}
						onchange={(e) => set(spec.key, e.currentTarget.value || undefined)}
					>
						{#if spec.default === null}
							<option value="" disabled={spec.required}>
								{spec.required ? "Choose one" : "(none)"}
							</option>
						{/if}
						{#each spec.choices as choice (choice.value)}
							<option value={choice.value}>{choice.label}</option>
						{/each}
					</select>
				{:else if spec.kind === "multi_choice"}
					<fieldset
						class="flex max-h-48 flex-col gap-1.5 overflow-y-auto rounded-lg border p-2"
						aria-label={spec.label}
					>
						{#each spec.choices as choice, i (choice.value)}
							{@const choiceId = `${id}-${i}`}
							<div class="flex items-center gap-2">
								<Checkbox
									id={choiceId}
									checked={list(spec.key, spec.default).includes(choice.value)}
									onCheckedChange={(on) => toggle(spec.key, spec.default, choice.value, on === true)}
								/>
								<Label for={choiceId} class="font-normal">{choice.label}</Label>
							</div>
						{:else}
							<p class="text-sm text-muted-foreground">Nothing to choose from.</p>
						{/each}
					</fieldset>
				{:else if spec.kind === "text"}
					<Input
						{id}
						value={typeof value[spec.key] === "string" ? value[spec.key] : spec.default}
						oninput={(e) => set(spec.key, e.currentTarget.value)}
					/>
				{:else if spec.kind === "integer"}
					<IntegerInput
						{id}
						min={spec.min}
						max={spec.max}
						value={typeof value[spec.key] === "number" ? (value[spec.key] as number) : spec.default}
						onvalue={(n) => set(spec.key, n)}
					/>
				{/if}
			{/if}
			{#if spec.help}
				<p class="text-xs text-muted-foreground">{spec.help}</p>
			{/if}
		</div>
	{/each}
</div>
