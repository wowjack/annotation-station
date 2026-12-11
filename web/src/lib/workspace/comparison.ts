/** Who applied what to one unit, code by code (SPEC §5.6). */
export interface Comparison {
	/** The coders who coded the unit: only they can agree or disagree about it. */
	coders: string[];
	/** For each code on the unit, who applied it. */
	by: Map<string, string[]>;
	/** Codes that every one of them applied, and codes that only some of them did. */
	agreed: number;
	differing: number;
}

/** Compares the codings of one unit, given as code ids by coder id. */
export function compareCodings(codings: Record<string, string[]>): Comparison {
	const coders = Object.keys(codings).filter((c) => (codings[c] ?? []).length > 0);
	const by = new Map<string, string[]>();
	for (const coder of coders)
		for (const code of codings[coder] ?? []) by.set(code, [...(by.get(code) ?? []), coder]);
	const agreed = [...by.values()].filter((who) => who.length === coders.length).length;
	return { coders, by, agreed, differing: by.size - agreed };
}

/** The comparison in words. */
export function summarize(c: Comparison, nameOf: (coder: string) => string): string {
	if (c.coders.length === 0) return "Nobody has coded this unit yet.";
	if (c.coders.length === 1)
		return `Only ${nameOf(c.coders[0] as string)} has coded this unit so far: nothing to compare.`;
	const codes = (n: number) => `${n} ${n === 1 ? "code" : "codes"}`;
	if (c.differing === 0) return `All ${c.coders.length} coders agree on ${codes(c.agreed)}.`;
	return `${c.coders.length} coders agree on ${codes(c.agreed)} and differ on ${c.differing}.`;
}
