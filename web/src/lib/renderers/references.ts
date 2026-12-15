/**
 * Codes named in text as `[[name]]` (SPEC §4.2), and search matches, as the pieces a text is
 * drawn from. A name that is no live code of the codebook stays as it was typed.
 */

/** Finds a live code of the codebook in use by its name. */
export interface CodeLookup {
	find(name: string): { name: string; color: string | null } | null;
}

export const noCodes: CodeLookup = { find: () => null };

export type Piece =
	| { kind: "text"; text: string; match: boolean }
	| { kind: "code"; name: string; color: string | null };

/** `[[`, a name on one line without brackets (at most 200 characters, as code names), `]]`. */
const REFERENCE = /\[\[([^[\]\n]{1,200})\]\]/gu;

/** The text with every reference to a code taken out as a piece of its own. */
export function references(text: string, codes: CodeLookup): Piece[] {
	const out: Piece[] = [];
	let at = 0;
	const plain = (to: number) => {
		if (to > at) out.push({ kind: "text", text: text.slice(at, to), match: false });
	};
	for (const m of text.matchAll(REFERENCE)) {
		const code = codes.find((m[1] ?? "").trim());
		if (!code) continue;
		plain(m.index);
		out.push({ kind: "code", name: code.name, color: code.color });
		at = m.index + m[0].length;
	}
	plain(text.length);
	return out;
}

/** Splits text pieces further where the search text occurs (literal, case-insensitive). */
export function marked(pieces: Piece[], search: string | null): Piece[] {
	const query = search?.trim() ? search : null;
	if (!query) return pieces;
	const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
	return pieces.flatMap((piece): Piece[] => {
		if (piece.kind !== "text") return [piece];
		const out: Piece[] = [];
		let at = 0;
		for (const m of piece.text.matchAll(pattern)) {
			if (m[0].length === 0) break;
			if (m.index > at)
				out.push({ kind: "text", text: piece.text.slice(at, m.index), match: false });
			out.push({ kind: "text", text: m[0], match: true });
			at = m.index + m[0].length;
		}
		if (at < piece.text.length || out.length === 0)
			out.push({ kind: "text", text: piece.text.slice(at), match: false });
		return out;
	});
}
