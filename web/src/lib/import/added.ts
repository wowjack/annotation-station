/** What was added to the project from a file, to be told once the project is open again. */
import { count } from "$lib/text";

export interface Added {
	file: string;
	/** Units that the project did not have. */
	units: number;
	/** Units that got other values. */
	updated: number;
	/** When the project as it was before was kept (SPEC §3.10). */
	kept: number;
}

export function told({ file, units, updated }: Added): string {
	const changed = `${count(updated, "unit")} got other values`;
	if (units === 0) return `${changed} from ${file}.`;
	const came = `${count(units, "unit was", "units were")} added from ${file}`;
	return updated === 0 ? `${came}.` : `${came}, and ${changed}.`;
}
