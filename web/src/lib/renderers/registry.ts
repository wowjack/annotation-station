/**
 * Renderers: how one field of one unit is drawn (web/ARCHITECTURE.md §8) — the UI's
 * plugin point. To add one: a component taking `RendererProps`, an entry below, an
 * end-to-end test that uses it, and a row in SPEC §6.4.
 */
import type { Component } from "svelte";
import type { Options } from "$lib/core";
import type { Neighbor } from "$lib/core/types/Neighbor";
import type { OptionSpec } from "$lib/core/types/OptionSpec";
import Text from "./Text.svelte";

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
	/** The previous and next unit in the same group, in view order. */
	prev: Neighbor | null;
	next: Neighbor | null;
	options: Options;
	/** The active search text, if any. */
	search: string | null;
}

export interface RendererDef {
	/** Stored in views; never change once released. */
	id: string;
	label: string;
	description: string;
	options: OptionSpec[];
	component: Component<RendererProps>;
}

const text: RendererDef = {
	id: "text",
	label: "Text",
	description: "The text, line breaks kept, search matches highlighted.",
	options: [],
	component: Text,
};

export const renderers: RendererDef[] = [text];

/** The renderer a view names, or `text` (with `known: false`) for an id this build lacks. */
export function rendererFor(id: string): { def: RendererDef; known: boolean } {
	const def = renderers.find((r) => r.id === id);
	return def ? { def, known: true } : { def: text, known: false };
}
