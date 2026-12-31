// Times the core's operations in a release WASM build against the budgets of
// crates/core/ARCHITECTURE.md §18. Run with `just bench`.
import { readFileSync } from "node:fs";
import { Bench, initSync } from "../../target/bench-pkg/annotation_station_bench.js";

initSync({
	module: readFileSync(
		new URL("../../target/bench-pkg/annotation_station_bench_bg.wasm", import.meta.url),
	),
});

const [units, coders, nodes] = [5000, 5, 300];
const t = performance.now();
const bench = new Bench(units, coders, nodes);
console.log(
	`setup: ${units} units × ${coders} coders, ${nodes} nodes (${(performance.now() - t).toFixed(0)} ms; its files are ${(bench.files_size() / 1024).toFixed(0)} KB)`,
);
console.log(`merge: ${bench.merge_open()} changes`);

function time(label, budget, fn, runs = 30) {
	for (let i = 0; i < 3; i++) fn();
	const samples = [];
	for (let i = 0; i < runs; i++) {
		const start = performance.now();
		fn();
		samples.push(performance.now() - start);
	}
	samples.sort((a, b) => a - b);
	const median = samples[Math.floor(runs / 2)];
	const worst = samples[runs - 1];
	const verdict =
		budget === null ? "" : median <= budget ? `within ${budget} ms` : `OVER ${budget} ms`;
	console.log(
		`${label.padEnd(46)} median ${median.toFixed(1).padStart(6)} ms   max ${worst.toFixed(1).padStart(6)} ms   ${verdict}`,
	);
	return budget === null || median <= budget;
}

const query = (query, members) => () => bench.query(JSON.stringify({ query, ...members }));
const page = (view) =>
	query("page", {
		view: { filters: [], group_by: [], order: { kind: "source" }, page_size: 50, ...view },
		page: 3,
	});
const download = (what, members) => () =>
	bench.export(JSON.stringify({ export: what, ...members }));
const [all, now] = [{ kind: "all" }, 1_796_400_000_000];

const ok = [
	time("command (plan + apply + rebuild effective state)", 20, () => bench.command()),
	time("Session::own_file: my coder file", 30, () => bench.own_file()),
	time("Session::open: read every file, rebuild", null, () => bench.open()),
	time("Project::files: write every file", null, () => bench.files()),
	time(
		"Page: grouped by question, sorted",
		5,
		page({
			group_by: ["question"],
			order: { kind: "sorted", keys: [{ field: "participant", descending: false }] },
		}),
	),
	time(
		"Page: filtered (uncoded by me), shuffled",
		5,
		page({
			filters: [{ kind: "coded", by: "me", coded: false }],
			order: { kind: "shuffled", seed: 3 },
		}),
	),
	time("Page: search over every field", 5, page({ filters: [{ kind: "text", query: "hundred" }] })),
	time("Codebook: tree with counts", null, query("codebook")),
	time(
		"Compare: disagreements among all units",
		null,
		query("compare", {
			view: { filters: [], group_by: [], order: { kind: "source" }, page_size: 50 },
			scope: all,
			show: "disagreements",
			page: 1,
		}),
	),
	time("Agreement: all units, all coders", 100, query("agreement", { scope: all })),
	time(
		"Summary: all units, by question",
		null,
		query("summary", { scope: all, source: "me", by_field: "question" }),
	),
	time("Export: codes.csv", null, download("codes")),
	time("Export: annotations.xlsx", null, download("workbook", { created_ms: now })),
	time(
		"Export: project bundle",
		null,
		download("bundle", { exported_ms: now, date: "2026-12-04" }),
	),
	time("Merge: open a file with what all others did", null, () => bench.merge_open(), 10),
	time("Merge: decide about one change, show the rest", 100, () => bench.merge_decide()),
	time("Merge: finish", null, () => bench.merge_accept(), 10),
].every(Boolean);
process.exit(ok ? 0 : 1);
