<script lang="ts">
	// The project's codebooks (SPEC §5.7): each reviewer codes with one of them, can make a
	// new one (empty or a copy), lock one that is done, delete one nobody needs, see what changed
	// between two and merge two into a new one. Everything here comes from the core.
	import { tick } from "svelte";
	import { Badge } from "$lib/components/ui/badge";
	import { Button } from "$lib/components/ui/button";
	import * as Dialog from "$lib/components/ui/dialog";
	import { Input } from "$lib/components/ui/input";
	import { Label } from "$lib/components/ui/label";
	import * as Table from "$lib/components/ui/table";
	import type { BookInfo } from "$lib/core/types/BookInfo";
	import type { Change } from "$lib/core/types/Change";
	import { count } from "$lib/text";
	import MergeCodebooks from "$lib/workspace/components/MergeCodebooks.svelte";
	import type { WorkspaceState } from "$lib/workspace/state.svelte";

	let { ws, onEdit }: { ws: WorkspaceState; onEdit: (id: string) => void } = $props();

	const books = $derived(ws.books.filter((b) => !b.unknown && !b.deleted));
	const deleted = $derived(ws.books.filter((b) => b.deleted));
	const mine = $derived(ws.info.my_codebook);
	const nameOf = (id: string) => ws.books.find((b) => b.id === id)?.name ?? id;
	const when = (t: number | null) => (t === null ? "" : new Date(t).toLocaleDateString());

	/** What happened last, in words. */
	let said = $state("");

	function made(book: BookInfo): string {
		const [a, b] = book.from;
		if (book.made_t === null) return "The project's first codebook";
		const by = book.made_by ? ` by ${ws.nameOf(book.made_by)}` : "";
		const what = b ? `Merge of "${a?.name}" and "${b.name}"` : a ? `Copy of "${a.name}"` : "Empty";
		return `${what}${by}, ${when(book.made_t)}`;
	}

	/** Codes with `id` from now on, and says what became of my codings. */
	function use(id: string) {
		let moved = 0;
		const ok = ws.run(() => {
			moved = ws.app.execute({ command: "use_codebook", codebook: id }).affected;
		});
		if (!ok) return;
		const waiting = ws.app.query({ query: "project" }).outdated;
		said = `You code with "${nameOf(id)}" now. ${count(moved, "coding")} moved to it.`;
		if (waiting > 0)
			said += ` ${count(waiting, "coding")} made with another codebook ${waiting === 1 ? "waits" : "wait"} for your review: filter for "Another codebook".`;
	}

	function lock(book: BookInfo) {
		ws.run(() =>
			ws.app.execute({ command: "lock_codebook", codebook: book.id, locked: !book.locked }),
		);
	}

	let list = $state<HTMLElement | null>(null);
	/** The codebook to delete, while asking. */
	let deleting = $state<BookInfo | null>(null);

	/** What a deleted codebook leaves, and who deleted it. */
	function fate(book: BookInfo): string {
		const left = count(book.codings, "coding");
		const gone = book.deleted;
		return gone ? `${left}, deleted by ${ws.nameOf(gone.by)}, ${when(gone.t)}` : left;
	}

	function others(book: BookInfo): string {
		const names = book.users.map((c) => ws.nameOf(c));
		if (names.length === 0) return "";
		return `${names.join(", ")} ${names.length === 1 ? "codes" : "code"} with it and can go on.`;
	}

	function remove(book: BookInfo) {
		if (ws.run(() => ws.app.execute({ command: "delete_codebook", codebook: book.id })))
			said = `Deleted "${book.name}".`;
		deleting = null;
	}

	/** The button goes with the row: the keyboard goes on from the list. */
	async function restore(book: BookInfo) {
		if (ws.run(() => ws.app.execute({ command: "restore_codebook", codebook: book.id })))
			said = `Restored "${book.name}".`;
		await tick();
		list?.focus();
	}

	// Making and renaming, in one dialog.
	let editing = $state<{ id: string | null; name: string; from: string; use: boolean } | null>(
		null,
	);

	function save() {
		const form = editing;
		if (!form) return;
		const name = form.name.trim();
		let created = "";
		const ok = ws.run(() => {
			if (form.id) ws.app.execute({ command: "rename_codebook", codebook: form.id, name });
			else
				created =
					ws.app.execute({
						command: "create_codebook",
						name,
						from: form.from || undefined,
					}).created[0] ?? "";
		});
		if (!ok) return;
		editing = null;
		if (created && form.use) use(created);
		else if (created) said = `Made "${name}".`;
	}

	// Comparing two codebooks.
	let older = $state("");
	let newer = $state("");
	/** By default the newest codebook, and the one it was made from. */
	const pair = $derived.by(() => {
		const to = books.find((b) => b.id === newer) ?? books.at(-1);
		const from =
			books.find((b) => b.id === older) ??
			books.find((b) => b.id === to?.from[0]?.id) ??
			books.find((b) => b.id !== to?.id);
		return { from: from?.id ?? "", to: to?.id ?? "" };
	});
	const changes = $derived(
		pair.from && pair.to && pair.from !== pair.to
			? ws.app.query({ query: "compare_codebooks", old: pair.from, new: pair.to }).changes
			: [],
	);
	const group = (name: string | null) => (name === null ? "the top level" : `"${name}"`);

	function inWords(change: Change): string {
		switch (change.kind) {
			case "added":
				return `Added "${change.name}"`;
			case "deleted":
				return `Deleted "${change.name}"`;
			case "merged":
				return `"${change.name}" merged into "${change.into}"`;
			case "unmerged":
				return `"${change.name}" is a code of its own again`;
			case "renamed":
				return `"${change.from}" renamed "${change.to}"`;
			case "described":
				return `"${change.name}": description changed`;
			case "recolored":
				return `"${change.name}": color changed`;
			case "moved":
				return `"${change.name}" moved from ${group(change.from)} to ${group(change.to)}`;
		}
	}
</script>

<div class="flex flex-col gap-6">
	<section
		bind:this={list}
		tabindex="-1"
		class="flex flex-col gap-3 outline-none"
		aria-labelledby="codebooks-title"
	>
		<div class="flex flex-wrap items-center gap-3">
			<h2 id="codebooks-title" class="text-base font-semibold">Codebooks</h2>
			<Button
				size="sm"
				onclick={() =>
				(editing = {
					id: null,
					name: "",
					from: (books.find((b) => b.id === mine) ?? books[0])?.id ?? "",
					use: true,
				})}
				>New codebook…</Button
			>
		</div>
		<p class="text-sm text-muted-foreground">
			Everyone codes with one codebook and can switch. A copy keeps the codes of the codebook it
			copies, so codings move over to it; codes that a newer codebook deleted wait for review. A
			locked codebook can be coded with but not changed.
		</p>
		<p class="text-sm empty:hidden" role="status" data-testid="codebooks-status">{said}</p>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>Codebook</Table.Head>
					<Table.Head>Made</Table.Head>
					<Table.Head class="text-right">Codes</Table.Head>
					<Table.Head>Coded with it</Table.Head>
					<Table.Head><span class="sr-only">Actions</span></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each books as book (book.id)}
					<Table.Row data-testid="codebook" data-codebook={book.id}>
						<Table.Cell>
							<span class="font-medium">{book.name}</span>
							{#if book.id === mine}
								<Badge variant="secondary">You code with this</Badge>
							{/if}
							{#if book.locked}
								<Badge
									variant="outline"
									title={book.lock_by
										? `Locked by ${ws.nameOf(book.lock_by)}, ${when(book.lock_t)}`
										: undefined}
									>Locked</Badge
								>
							{/if}
						</Table.Cell>
						<Table.Cell class="text-sm text-muted-foreground">
							{made(book)}
							{#if book.lock_by}
								<span class="block"
									>{book.locked ? "Locked" : "Unlocked"}
									by {ws.nameOf(book.lock_by)}, {when(book.lock_t)}</span
								>
							{/if}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{book.codes}</Table.Cell>
						<Table.Cell class="text-sm">
							{book.users.map((c) => ws.nameOf(c)).join(", ") || "Nobody"}
							<span class="block text-xs text-muted-foreground"
								>{count(book.codings, "coding")}</span
							>
						</Table.Cell>
						<Table.Cell>
							<div class="flex flex-wrap justify-end gap-1">
								{#if book.id !== mine}
									<Button variant="outline" size="xs" onclick={() => use(book.id)}
										>Code with this</Button
									>
									<Button
										variant="ghost"
										size="xs"
										disabled={book.locked}
										onclick={() => onEdit(book.id)}
										>Edit</Button
									>
								{/if}
								<Button
									variant="ghost"
									size="xs"
									onclick={() => (editing = { id: null, name: `Copy of ${book.name}`, from: book.id, use: true })}
									>Copy…</Button
								>
								<Button
									variant="ghost"
									size="xs"
									disabled={book.locked}
									onclick={() => (editing = { id: book.id, name: book.name, from: "", use: false })}
									>Rename…</Button
								>
								<Button variant="ghost" size="xs" onclick={() => lock(book)}
									>{book.locked ? "Unlock" : "Lock"}</Button
								>
								<!-- The first one always stays, and one has to code with something. -->
								{#if book.id !== mine && book.made_t !== null}
									<Button
										variant="ghost"
										size="xs"
										disabled={book.locked}
										onclick={() => (deleting = book)}
										>Delete…</Button
									>
								{/if}
							</div>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
		{#if deleted.length > 0}
			<h3 id="deleted-title" class="text-sm font-semibold">Deleted</h3>
			<ul class="flex flex-col divide-y text-sm" aria-labelledby="deleted-title">
				{#each deleted as book (book.id)}
					<li class="flex flex-wrap items-center gap-2 py-1.5" data-testid="deleted-codebook">
						<span class="font-medium">{book.name}</span>
						{#if book.id === mine}
							<Badge variant="secondary">You code with this</Badge>
						{/if}
						<span class="text-muted-foreground">{fate(book)}</span>
						<Button
							variant="outline"
							size="xs"
							class="ml-auto"
							aria-label={`Restore ${book.name}`}
							onclick={() => restore(book)}
							>Restore</Button
						>
					</li>
				{/each}
			</ul>
		{/if}
	</section>

	{#if books.length > 1}
		<section class="flex flex-col gap-3" aria-labelledby="changes-title">
			<div class="flex flex-wrap items-center gap-3 text-sm">
				<h2 id="changes-title" class="text-base font-semibold">What changed</h2>
				<div class="flex items-center gap-1.5">
					<label for="changes-from">From</label>
					<select
						id="changes-from"
						class="native-select max-w-60"
						value={pair.from}
						onchange={(e) => (older = e.currentTarget.value)}
					>
						{#each books as book (book.id)}
							<option value={book.id}>{book.name}</option>
						{/each}
					</select>
				</div>
				<div class="flex items-center gap-1.5">
					<label for="changes-to">to</label>
					<select
						id="changes-to"
						class="native-select max-w-60"
						value={pair.to}
						onchange={(e) => (newer = e.currentTarget.value)}
					>
						{#each books as book (book.id)}
							<option value={book.id}>{book.name}</option>
						{/each}
					</select>
				</div>
			</div>
			{#if pair.from === pair.to}
				<p class="text-sm text-muted-foreground">Choose two different codebooks.</p>
			{:else if changes.length === 0}
				<p class="text-sm text-muted-foreground" data-testid="no-changes">
					They have the same codes and groups.
				</p>
			{:else}
				<ul class="flex flex-col gap-1 text-sm" aria-label="Changes" data-testid="changes">
					{#each changes as change, i (i)}
						<li data-kind={change.kind}>
							{inWords(change)}
							{#if change.kind === "described"}
								<span class="block pl-4 text-xs text-muted-foreground"
									>Was: {change.from || "(none)"}. Now: {change.to || "(none)"}</span
								>
							{/if}
						</li>
					{/each}
				</ul>
			{/if}
		</section>

		<MergeCodebooks
			{ws}
			{books}
			onMerged={(id, name, then) => {
			if (then) use(id);
			else said = `Made "${name}".`;
		}}
		/>
	{/if}
</div>

{#if deleting}
	{@const book = deleting}
	<Dialog.Root
		open={true}
		onOpenChange={(open) => {
			if (!open) deleting = null;
		}}
	>
		<Dialog.Content
			onCloseAutoFocus={(e) => {
				// Its button may have gone with the row.
				if (ws.books.find((b) => b.id === book.id)?.deleted) {
					e.preventDefault();
					list?.focus();
				}
			}}
		>
			<Dialog.Header>
				<Dialog.Title>Delete "{book.name}"?</Dialog.Title>
				<Dialog.Description>
					It will not be offered any more.
					{#if book.codings > 0}
						{count(book.codings, "coding")}
						made with it {book.codings === 1 ? "stays" : "stay"}.
					{/if}
					{others(book)}
					You can restore it.
				</Dialog.Description>
			</Dialog.Header>
			<div class="flex gap-2">
				<Button variant="destructive" onclick={() => remove(book)}>Delete</Button>
				<Button variant="ghost" onclick={() => (deleting = null)}>Cancel</Button>
			</div>
		</Dialog.Content>
	</Dialog.Root>
{/if}

{#if editing}
	<Dialog.Root
		open={true}
		onOpenChange={(open) => {
			if (!open) editing = null;
		}}
	>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{editing.id ? "Rename codebook" : "New codebook"}</Dialog.Title>
			</Dialog.Header>
			<form
				class="flex flex-col gap-3"
				onsubmit={(e) => {
					e.preventDefault();
					save();
				}}
			>
				<div class="flex flex-col gap-1.5">
					<Label for="codebook-name">Name</Label>
					<Input id="codebook-name" maxlength={200} bind:value={editing.name} required />
				</div>
				{#if !editing.id}
					<div class="flex flex-col gap-1.5">
						<Label for="codebook-from">Start from</Label>
						<select id="codebook-from" class="native-select max-w-60" bind:value={editing.from}>
							<option value="">Nothing (empty)</option>
							{#each books as book (book.id)}
								<option value={book.id}>A copy of "{book.name}"</option>
							{/each}
						</select>
					</div>
					<label class="flex items-center gap-2 text-sm">
						<input type="checkbox" bind:checked={editing.use}>
						Code with it from now on
					</label>
				{/if}
				<div class="flex gap-2">
					<Button type="submit" disabled={editing.name.trim() === ""}
						>{editing.id ? "Rename" : "Make it"}</Button
					>
					<Button variant="ghost" onclick={() => (editing = null)}>Cancel</Button>
				</div>
			</form>
		</Dialog.Content>
	</Dialog.Root>
{/if}
