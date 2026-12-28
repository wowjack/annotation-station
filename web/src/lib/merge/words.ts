/**
 * The changes of a merge in words (SPEC §3.9). What a change is and what becomes of it comes from
 * the core; here it is only said.
 */
import type { About } from "$lib/core/types/About";
import type { ChangeView } from "$lib/core/types/ChangeView";
import type { MergeItem } from "$lib/core/types/MergeItem";
import type { MergeValue } from "$lib/core/types/MergeValue";
import type { Part } from "$lib/core/types/Part";
import type { Section } from "$lib/core/types/Section";
import { SETUP_PARTS, setupInWords } from "$lib/setup-words";
import { count } from "$lib/text";

/** Who I am, and what everybody is called. */
export interface Coders {
	me: string;
	name: (coder: string) => string;
}

export const SECTIONS: Record<Section, string> = {
	project: "Project",
	coders: "Coders",
	units: "Units",
	codebooks: "Codebooks",
	codings: "Codings",
	consensus: "Consensus",
	comments: "Comments",
};

const PARTS: Record<Exclude<Part, "deleted">, string> = {
	name: "Name",
	description: "Description",
	color: "Color",
	parent: "Place",
	merged_into: "Merged into",
};

/** One kind of value. */
type Of<K extends MergeValue["value"]> = Extract<MergeValue, { value: K }>;
const as = <K extends MergeValue["value"]>(kind: K, value: MergeValue | null): Of<K> | null =>
	value?.value === kind ? (value as Of<K>) : null;

/** There is nothing: not even something that is withheld. */
const nothing = (value: MergeValue | null): boolean =>
	value === null ||
	(value.value === "comment" && value.text === null) ||
	(value.value === "codes" && value.codes === null && !value.flag);

const quoted = (text: string) => `"${text}"`;
const kindOf = (node: string) => (node.startsWith("g_") ? "group" : "code");

/** Names in a row: "Ana", "Ana and Bo", "Ana, Bo and Cy". */
export function listed(names: string[]): string {
	const last = names.at(-1) ?? "";
	return names.length < 2 ? last : `${names.slice(0, -1).join(", ")} and ${last}`;
}

/** Where a code or group is. */
const place = (groups: string[]): string =>
	groups.length === 0 ? "the top level" : groups.join(" › ");

/** How many units of an import are new here: others can be there from another file. */
const newOf = (added: Of<"import">): string => {
	if (added.new === added.units) return "all new";
	return `${added.new === 0 ? "none" : added.new} of them new`;
};

/** What kind of thing something new is about. */
export function kind(about: About): string {
	switch (about.about) {
		case "setup":
		case "independent":
		case "uses":
			return "Project";
		case "coder":
		case "coder_name":
			return "Coder";
		case "batch":
			return "Import";
		case "unit":
			return "Unit";
		case "new_codebook":
		case "codebook":
			return "Codebook";
		case "new_node":
		case "node":
			return kindOf(about.node) === "group" ? "Group" : "Code";
		case "order":
			return "Order";
		case "coding":
			return "Coding";
		case "consensus":
			return "Consensus";
		case "comment":
			return "Comment";
	}
}

/** What something new is about, in a few words. */
export function title({ about, name, node, unit }: MergeItem): string {
	if (unit) return unit.groups.join(" › ") || `Unit ${unit.id}`;
	if (about.about === "setup") return SETUP_PARTS[about.part];
	if (about.about === "independent") return "Independent coding";
	if (about.about === "uses") return "The codebook you code with";
	return name ?? node?.name ?? kind(about);
}

/** This work was left out in my copy, and its coder changed it since. */
const wasLeftOut = ({ why }: ChangeView): boolean => why?.why === "left_out_before";

/** Leaving out has to do with it, now or before. */
export const onLeavingOut = (view: ChangeView): boolean => view.ruled || wasLeftOut(view);

/** What happened, in a few words. */
export function happened(view: ChangeView, coders: Coders): string {
	const { change, mine, theirs } = view;
	/** What somebody decided, and about whose work. */
	const ruled = (coder: string, what: string) =>
		`${coder === coders.me ? "your" : `${coders.name(coder)}'s`} ${what} ${nothing(theirs) ? "left out" : "brought back"}`;
	switch (change.about) {
		case "setup":
			return "changed";
		case "independent":
			return as("on", theirs)?.on ? "turned on" : "turned off";
		case "uses":
			return `now ${quoted(as("text", theirs)?.text ?? "")}`;
		case "coder": {
			const their = as("coder", theirs);
			if (!their) return "";
			if (!their.counts) return "left out";
			if (mine !== null) return view.ruled ? "brought back" : "more work since it was left out";
			const work = [count(their.codings, "coding"), count(their.comments, "comment")];
			return `new coder: ${work.join(", ")}`;
		}
		case "coder_name":
			return `was called ${quoted(as("text", mine)?.text ?? "")}`;
		case "batch": {
			const added = as("import", theirs);
			if (!added) return "";
			if (mine !== null) return added.counts ? "brought back" : "left out";
			const known = added.units > added.new;
			return `${count(added.units, "unit")} added${known ? `, ${newOf(added)}` : ""}`;
		}
		case "unit":
			if (as("unit", theirs)?.fields === null) return "left out";
			return as("unit", mine)?.fields === null ? "brought back" : "other values";
		case "new_codebook":
			return `new codebook with ${count(as("new_codebook", theirs)?.codes ?? 0, "code")}`;
		case "codebook": {
			if (change.part === "name") return renamed(view);
			const on = as("on", theirs)?.on;
			if (change.part === "locked") return on ? "locked" : "unlocked";
			return on ? "deleted" : "restored";
		}
		case "new_node":
			return `new ${kindOf(change.node)}`;
		case "node":
			return changed(view, change.part);
		case "order":
			return "another order";
		case "coding":
			if (view.ruled) return ruled(change.coder, "coding");
			if (nothing(theirs)) return "taken away";
			if (wasLeftOut(view)) return "changed since it was left out";
			return nothing(mine) ? "new" : "changed";
		case "consensus":
			return nothing(theirs) ? "cleared" : nothing(mine) ? "new" : "changed";
		case "comment":
			if (view.ruled) return ruled(change.coder, "comment");
			if (nothing(theirs)) return "deleted";
			if (wasLeftOut(view)) return "edited since it was left out";
			return mine === null ? "new" : "edited";
	}
}

const renamed = ({ mine, theirs }: ChangeView): string =>
	`renamed from ${quoted(as("text", mine)?.text ?? "")} to ${quoted(as("text", theirs)?.text ?? "")}`;

/** What happened to a code or group that both copies have. */
function changed(view: ChangeView, part: Part): string {
	const { mine, theirs } = view;
	switch (part) {
		case "name":
			return renamed(view);
		case "description":
			if (as("text", theirs)?.text === "") return "description removed";
			return as("text", mine)?.text === "" ? "described" : "described anew";
		case "color":
			return "recolored";
		case "parent":
			return `moved to ${place(as("place", theirs)?.groups ?? [])}`;
		case "merged_into": {
			const into = as("node", theirs)?.node;
			return into ? `merged into ${quoted(into.name)}` : "not merged any more";
		}
		case "deleted":
			return as("on", theirs)?.on ? "deleted" : "restored";
	}
}

/** What stands above a change where it is shown in full: which part it is about, or what happened. */
export function heading(view: ChangeView, coders: Coders): string {
	const { change } = view;
	const text = happened(view, coders);
	switch (change.about) {
		case "setup":
			return SETUP_PARTS[change.part];
		case "independent":
			return "Independent coding";
		case "uses":
			return "The codebook you code with";
		case "coder_name":
			return "Name";
		case "order":
			return "Order of the codes and groups in it";
		case "codebook":
		case "node":
			if (change.part === "deleted" || change.part === "locked") break;
			return PARTS[change.part];
		case "coding":
			if (view.ruled) break;
			return `Codes and flag: ${text}`;
		case "consensus":
			return `Consensus: ${text}`;
		case "comment":
			if (view.ruled) break;
			return `Comment: ${text}`;
	}
	return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Whose value the other copy has: "Bo's", or "The file's" for my own and if nobody says. */
export function whose({ by }: ChangeView, coders: Coders): string {
	return by === null || by.by === coders.me ? "The file's" : `${coders.name(by.by)}'s`;
}

/** What has to be considered about a change, or why it has to be decided. */
export function reason({ change, why, theirs, nodes }: ChangeView): string | null {
	if (why === null) return null;
	const names = listed(nodes.map((n) => quoted(n.name)));
	switch (why.why) {
		case "both_changed":
			if (change.about === "coding") return "You coded this unit differently in the two copies.";
			return change.about === "consensus"
				? "The two copies agreed on something different."
				: "Both copies changed this, and neither knew of the other.";
		case "same_name":
			return "Your copy has one with this name in another place. Is it the same?";
		case "other_description":
			return "Both copies have it, but describe it differently.";
		case "cannot_both_hold":
			return `Your copy did something else with ${names}, and the two cannot both hold.`;
		// What stands above the change says so.
		case "left_out_before":
			return null;
		case "changed_since": {
			const uses = why.uses > 0 ? `uses it in ${count(why.uses, "coding")}` : "";
			const went = [names && `changed ${names}`, uses].filter((s) => s !== "").join(" and ");
			if (change.about === "codebook" && change.part === "locked")
				return `The lock sets the codebook back to what it was then. Your copy has since changed ${names}.`;
			return as("on", theirs)?.on
				? `Whoever deleted it did not know that your copy ${went}.`
				: `Your copy deleted it, but the file ${went}.`;
		}
	}
}

/** What it means to leave a change out. */
export function ifLeftOut(view: ChangeView, coders: Coders): string {
	const { change, mine, theirs } = view;
	switch (change.about) {
		case "coder":
			if (as("coder", theirs)?.counts === false) return "Their work goes on counting.";
			return mine === null
				? "Nothing they did will be shown, counted or exported. You can bring it back later."
				: "They stay left out.";
		case "batch":
			if (as("import", theirs)?.counts === false) return "These units go on counting.";
			return mine === null
				? "None of these units will be shown, counted or exported. You can bring them back later."
				: "They stay left out.";
		case "new_codebook":
			return "It goes to the deleted codebooks.";
		case "new_node":
			return "It goes to the trash, and codings count without it.";
		case "coding": {
			if (change.coder === coders.me) return STAYS;
			if (nothing(theirs)) return "It goes on counting.";
			const gone = "It will not be shown, counted or exported. You can bring it back later.";
			return nothing(mine) ? gone : `${gone} What was there before does not come back.`;
		}
		case "comment":
			return nothing(theirs)
				? "It is still shown."
				: "It will not be shown. You can bring it back later.";
		default:
			return STAYS;
	}
}

const STAYS = "It stays as it is in your copy.";

/** One way to settle a change: what is chosen, what that means, and what then holds. */
export interface Option {
	choice: "take" | "leave" | "write";
	label: string;
	note: string | null;
	value: MergeValue | null;
}

/** The ways to settle a change that is not about a new code or group. */
export function options(view: ChangeView, coders: Coders): Option[] {
	const { change, ask, mine, theirs } = view;
	if (!ask) {
		const note = ifLeftOut(view, coders);
		const value = note === STAYS ? mine : null;
		return [
			{ choice: "take", label: "Take in", note: null, value: theirs },
			{ choice: "leave", label: "Leave out", note, value },
		];
	}
	const on = as("on", theirs)?.on;
	if (change.about === "node" && change.part === "deleted")
		return [
			{ choice: "leave", label: on ? "Keep it" : "Keep it deleted", note: null, value: null },
			{ choice: "take", label: on ? "Delete it" : "Restore it", note: null, value: null },
		];
	if (change.about === "codebook" && change.part !== "name") {
		const [no, yes] =
			change.part === "locked"
				? [on ? "Do not lock it" : "Keep it locked", on ? "Lock it" : "Unlock it"]
				: [on ? "Keep it" : "Keep it deleted", on ? "Delete it" : "Restore it"];
		return [
			{ choice: "leave", label: no, note: null, value: null },
			{ choice: "take", label: yes, note: null, value: null },
		];
	}
	const out: Option[] = [
		{ choice: "leave", label: "Keep yours", note: null, value: mine },
		{ choice: "take", label: `Use ${lower(whose(view, coders))}`, note: null, value: theirs },
	];
	if (longest(change) !== null)
		out.push({ choice: "write", label: "Write it", note: null, value: null });
	return out;
}

/** "The file's" in a sentence. A name stays as it is. */
const lower = (text: string) => text.replace(/^The /, "the ");

/** How long a text can be that is written for this; `null` if none can. */
export function longest(about: About): number | null {
	if (about.about === "codebook") return about.part === "name" ? 200 : null;
	if (about.about !== "node") return null;
	return about.part === "name" ? 200 : about.part === "description" ? 10_000 : null;
}

/** Who made what is new about something: "Bo", "Bo, Cy". */
export function makers({ changes }: MergeItem, coders: Coders): string {
	const all = changes.flatMap(({ by }) => (by === null ? [] : [by.by]));
	return [...new Set(all)].map((who) => (who === coders.me ? "You" : coders.name(who))).join(", ");
}

/** What becomes of everything that is new about one thing. */
export type Outcome = "open" | "in" | "same" | "out" | "some" | "shown";

export const OUTCOMES: Record<Outcome, string> = {
	open: "To decide",
	in: "Comes in",
	same: "Same as yours",
	out: "Left out",
	some: "Partly left out",
	shown: "Only shown",
};

export function outcome({ changes }: MergeItem): Outcome {
	const fates = changes.map((c) => c.fate.fate).filter((fate) => fate !== "shown");
	if (fates.length === 0) return "shown";
	if (fates.includes("open")) return "open";
	if (fates.includes("same")) return "same";
	const out = fates.filter((fate) => fate === "leave").length;
	return out === 0 ? "in" : out === fates.length ? "out" : "some";
}

/** A value that can be said in a few words; `null` for any other. */
export function inWords(about: About, value: MergeValue): string | null {
	switch (value.value) {
		case "on":
			if (about.about === "independent") return value.on ? "On" : "Off";
			if (about.about === "codebook" && about.part === "locked")
				return value.on ? "Locked" : "Not locked";
			return value.on ? "Deleted" : "Not deleted";
		case "place":
			return value.groups.length === 0 ? "At the top level" : value.groups.join(" › ");
		case "setup":
			return about.about === "setup" ? setupInWords(about.part, value.setup, value.filters) : null;
		case "new_codebook": {
			const from = value.from.map(quoted);
			const [one, two] = from;
			const made = two ? `, merged from ${one} and ${two}` : one ? `, a copy of ${one}` : "";
			return `${count(value.codes, "code")}${made}${value.locked ? ", locked" : ""}`;
		}
		case "coder":
			if (!value.counts) return "Nothing they did counts";
			return `${count(value.codings, "coding")}, ${count(value.comments, "comment")}`;
		case "import":
			if (!value.counts) return "None of these units counts";
			return `${count(value.units, "unit")}, ${newOf(value)}`;
		default:
			return null;
	}
}
