/**
 * An in-memory fake of the directory-handle API subset the app uses (web/ARCHITECTURE.md §14.1).
 * As in browsers, writes replace a file only on `close()`, a writable that was closed or aborted
 * is of no use any more, and names that could lead out of a directory are refused.
 */

/** Refuses what no entry can be called, as the File System Standard says. */
function checkName(name: string): void {
	if (name === "" || name === "." || name === ".." || /[/\\]/.test(name))
		throw new TypeError(`"${name}" is not the name of a file or directory`);
}

/** Counts the changes to a file system, and can put an end to them. */
export class FakeClock {
	changes = 0;
	/** After this many changes nothing works any more, as when the browser is closed. */
	endsAfter = Number.POSITIVE_INFINITY;

	constructor(public now = 1_000) {}

	tick(): number {
		this.now += 1;
		return this.now;
	}

	/** Called before each change. */
	change(): void {
		if (this.changes >= this.endsAfter) throw new Error("the browser was closed");
		this.changes += 1;
	}
}

export class FakeFile {
	readonly kind = "file";
	content: Uint8Array = new Uint8Array();
	lastModified = 0;
	/** When set, `failsAt` rejects with it. */
	failWrites: DOMException | null = null;
	/** The step of writing at which it does. */
	failsAt: "createWritable" | "write" | "close" = "createWritable";

	constructor(
		readonly name: string,
		private readonly clock: FakeClock,
	) {}

	async getFile() {
		const bytes = this.content;
		return {
			size: bytes.length,
			lastModified: this.lastModified,
			arrayBuffer: async () => bytes.slice().buffer,
		};
	}

	async createWritable(options?: { keepExistingData?: boolean }) {
		const step = (at: typeof this.failsAt) => {
			if (this.failWrites && this.failsAt === at) throw this.failWrites;
		};
		step("createWritable");
		// Like the swap file of a browser: what is written goes on where the last write ended.
		let swap = options?.keepExistingData ? this.content.slice() : new Uint8Array();
		let position = 0;
		let open = true;
		const use = () => {
			if (!open) throw new TypeError("the stream is closed or was aborted");
		};
		return {
			write: async (bytes: Uint8Array) => {
				use();
				try {
					step("write");
				} catch (e) {
					open = false; // an error ends a stream
					throw e;
				}
				const longer = new Uint8Array(Math.max(swap.length, position + bytes.length));
				longer.set(swap);
				longer.set(bytes, position);
				position += bytes.length;
				swap = longer;
			},
			close: async () => {
				use();
				open = false;
				step("close");
				this.clock.change();
				this.content = swap;
				this.lastModified = this.clock.tick();
			},
			abort: async () => {
				open = false;
			},
		};
	}
}

export class FakeDir {
	readonly kind = "directory";
	readonly children = new Map<string, FakeDir | FakeFile>();

	constructor(
		readonly name = "root",
		readonly clock = new FakeClock(),
	) {}

	async getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<FakeDir> {
		checkName(name);
		const found = this.children.get(name);
		if (found instanceof FakeDir) return found;
		if (found || !options?.create)
			throw new DOMException(name, found ? "TypeMismatchError" : "NotFoundError");
		this.clock.change();
		const dir = new FakeDir(name, this.clock);
		this.children.set(name, dir);
		return dir;
	}

	async getFileHandle(name: string, options?: { create?: boolean }): Promise<FakeFile> {
		checkName(name);
		const found = this.children.get(name);
		if (found instanceof FakeFile) return found;
		if (found || !options?.create)
			throw new DOMException(name, found ? "TypeMismatchError" : "NotFoundError");
		this.clock.change();
		const file = new FakeFile(name, this.clock);
		this.children.set(name, file);
		return file;
	}

	async removeEntry(name: string, options?: { recursive?: boolean }): Promise<void> {
		checkName(name);
		const found = this.children.get(name);
		if (!found) throw new DOMException(name, "NotFoundError");
		if (found instanceof FakeDir && found.children.size > 0 && !options?.recursive)
			throw new DOMException(name, "InvalidModificationError");
		this.clock.change();
		this.children.delete(name);
	}

	async *entries(): AsyncIterable<[string, FakeDir | FakeFile]> {
		// What is added or removed meanwhile does not matter.
		yield* [...this.children];
	}

	/** Test helper: the file at a path, if any. */
	file(path: string): FakeFile | undefined {
		let found: FakeDir | FakeFile | undefined = this;
		for (const name of path.split("/"))
			found = found instanceof FakeDir ? found.children.get(name) : undefined;
		return found instanceof FakeFile ? found : undefined;
	}

	/** Test helper: writes a file directly, as another program would. */
	put(path: string, content: Uint8Array | string): FakeFile {
		const parts = path.split("/");
		let dir: FakeDir = this;
		for (const part of parts.slice(0, -1)) {
			let next = dir.children.get(part);
			if (!(next instanceof FakeDir)) {
				next = new FakeDir(part, this.clock);
				dir.children.set(part, next);
			}
			dir = next;
		}
		const name = parts[parts.length - 1] as string;
		const file = (dir.children.get(name) as FakeFile | undefined) ?? new FakeFile(name, this.clock);
		file.content = typeof content === "string" ? new TextEncoder().encode(content) : content;
		file.lastModified = this.clock.tick();
		dir.children.set(name, file);
		return file;
	}

	/** Test helper: removes a file, as another program would. */
	remove(path: string): void {
		const parts = path.split("/");
		const name = parts.pop() as string;
		let dir: FakeDir = this;
		for (const part of parts) dir = dir.children.get(part) as FakeDir;
		dir.children.delete(name);
	}

	asHandle(): FileSystemDirectoryHandle {
		return this as unknown as FileSystemDirectoryHandle;
	}
}
