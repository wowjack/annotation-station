/** What the columns are for (SPEC §6.1), part by part and in words. */
import type { Setup } from "$lib/core/types/Setup";
import type { SetupPart } from "$lib/core/types/SetupPart";
import type { ShownField } from "$lib/core/types/ShownField";
import { rendererFor, resolveOptions } from "$lib/renderers/registry";

export const SETUP_PARTS: Record<SetupPart, string> = {
	group_by: "Group by",
	order: "Order",
	show: "Shown",
	codes: "Codes",
	layout: "Layout",
	page_size: "Units per page",
	filters: "Filters",
};

const LAYOUTS: Record<Setup["layout"], string> = {
	focus: "one at a time",
	list: "a list",
	table: "a table",
};

/** A field, and how it is shown if that is not as plain text everywhere. */
function shown({ field, renderer, options, table }: ShownField): string {
	const { def, known } = rendererFor(renderer);
	const how: string[] = [];
	if (!known) how.push(renderer);
	else if (def.id !== "text") {
		const chosen = Object.values(resolveOptions(def.options, options)).map(String);
		how.push([def.label.toLowerCase(), ...chosen].join(", "));
	}
	if (!table) how.push("not in tables");
	return how.length > 0 ? `${field} (${how.join("; ")})` : field;
}

/** `filters` are those of the setup, as the core says them. */
export function setupInWords(part: SetupPart, setup: Setup, filters: string[]): string {
	const { order } = setup;
	switch (part) {
		case "group_by":
			return setup.group_by.join(", then ") || "nothing";
		case "order":
			if (order.kind !== "sorted") return order.kind === "source" ? "as imported" : "shuffled";
			return order.keys.map((k) => `${k.field}${k.descending ? " (descending)" : ""}`).join(", ");
		case "show":
			return setup.show.map(shown).join(", ");
		case "codes":
			return setup.codes ? `${setup.codes.field}, as "${setup.codes.label}"` : "none";
		case "layout":
			return LAYOUTS[setup.layout];
		case "page_size":
			return String(setup.page_size);
		case "filters":
			return filters.length > 0 ? `units where: ${filters.join("; ")}` : "every unit";
	}
}
