/**
 * Renderers: how one field of one unit is drawn (web/ARCHITECTURE.md §8) — the UI's
 * plugin point. To add one: a component taking `RendererProps`, an entry below, an
 * end-to-end test that uses it, and a row in SPEC §6.4.
 */
import type { Component } from "svelte";
import { diffLines, type Options } from "$lib/core";
import type { DiffLine } from "$lib/core/types/DiffLine";
import type { Neighbor } from "$lib/core/types/Neighbor";
import type { OptionSpec } from "$lib/core/types/OptionSpec";
import type { OptionValue } from "$lib/core/types/OptionValue";
import Code from "./Code.svelte";
import DiffPrev from "./DiffPrev.svelte";
import Featured from "./Featured.svelte";
import { LANGUAGES } from "./languages";
import type { CodeLookup } from "./references";
import Text from "./Text.svelte";

/** What a renderer may ask of the core. */
export interface RendererCore {
	diffLines(oldText: string, newText: string): DiffLine[];
}

export const rendererCore: RendererCore = { diffLines };

/** A unit as a renderer sees it: its id and every field's value. */
export interface UnitView {
	id: string;
	fields: Record<string, string>;
}

export interface RendererProps {
	/** This field's value on this unit. */
	value: string;
	field: string;
	unit: UnitView;
	/** The previous and next unit in the same group, in the order shown. */
	prev: Neighbor | null;
	next: Neighbor | null;
	/** The setup's options for this field, checked against the renderer's specs. */
	options: Options;
	/** The active search text, if any. */
	search: string | null;
	/** The live codes of the codebook in use, by name, for text that names them. */
	codes: CodeLookup;
	core: RendererCore;
}

export interface RendererDef {
	/** Stored in the setup; never change once released. */
	id: string;
	label: string;
	description: string;
	options: OptionSpec[];
	component: Component<RendererProps>;
}

const text: RendererDef = {
	id: "text",
	label: "Text",
	description:
		"The text, line breaks kept, codes named as [[code]] shown as chips, search matches highlighted.",
	options: [],
	component: Text,
};

const featured: RendererDef = {
	id: "featured",
	label: "Featured text",
	description:
		"The text larger, in a box of its own across the whole width, for the field that matters most.",
	options: [],
	component: Featured,
};

const language: OptionSpec = {
	key: "language",
	label: "Language",
	help: "For syntax colors.",
	required: true,
	kind: "choice",
	choices: LANGUAGES.map((l) => ({ value: l.id, label: l.label })),
	default: "plain",
};

const code: RendererDef = {
	id: "code",
	label: "Code",
	description: "Source code with line numbers and syntax colors.",
	options: [language],
	component: Code,
};

const diffPrev: RendererDef = {
	id: "diff-prev",
	label: "Changes since previous",
	description:
		"What changed compared with the previous unit in the same group, as a line diff; the first unit of a group is shown whole.",
	options: [language],
	component: DiffPrev,
};

export const renderers: RendererDef[] = [text, featured, code, diffPrev];

/** The renderer the setup names, or `text` (with `known: false`) for an id this build lacks. */
export function rendererFor(id: string): { def: RendererDef; known: boolean } {
	const def = renderers.find((r) => r.id === id);
	return def ? { def, known: true } : { def: text, known: false };
}

/**
 * The setup's options for a renderer, checked against its specs. It comes from shared
 * files, so a value that is missing, of the wrong kind or not among the choices is
 * replaced by the default, and keys the renderer does not know are dropped.
 */
export function resolveOptions(specs: OptionSpec[], options: Options): Options {
	const out: Options = {};
	for (const spec of specs) {
		const v: OptionValue | undefined = options[spec.key];
		const allowed = (x: unknown) => "choices" in spec && spec.choices.some((c) => c.value === x);
		let ok: boolean;
		switch (spec.kind) {
			case "choice":
				ok = allowed(v);
				break;
			case "multi_choice":
				ok = Array.isArray(v) && v.every(allowed);
				break;
			case "text":
				ok = typeof v === "string";
				break;
			case "integer":
				ok = Number.isSafeInteger(v) && (v as number) >= spec.min && (v as number) <= spec.max;
				break;
			case "flag":
				ok = typeof v === "boolean";
				break;
		}
		if (ok && v !== undefined) out[spec.key] = v;
		else if (spec.default !== null) out[spec.key] = spec.default;
	}
	return out;
}
