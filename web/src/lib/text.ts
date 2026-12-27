/** "1 unit", "3 units". */
export function count(n: number, one: string, many = `${one}s`): string {
	return `${n} ${n === 1 ? one : many}`;
}

/** A point in time, to the minute, as the browser's language writes it. */
export function moment(t: number): string {
	return new Date(t).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}
