/** "1 unit", "3 units". */
export function count(n: number, one: string, many = `${one}s`): string {
	return `${n} ${n === 1 ? one : many}`;
}

/** How long something takes, roughly: "12 minutes", "50 hours". */
export function duration(ms: number): string {
	const minutes = Math.round(ms / 60_000);
	return minutes < 90 ? count(minutes, "minute") : count(Math.round(minutes / 60), "hour");
}

/** A point in time, to the minute, as the browser's language writes it. */
export function moment(t: number): string {
	return new Date(t).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}
