// An in-memory origin-private file system for Playwright's Linux WebKit, which has none
// (web/ARCHITECTURE.md §10). It lets projects in the browser run on WebKit's engine, and says
// nothing about how Safari itself stores files: that is the manual check in TESTING.md.
// The content is lost when the page reloads. Injected by conftest.py before the app loads.
(() => {
	const fail = (name) => {
		throw new DOMException(`fake OPFS: ${name}`, name);
	};
	// What the File System Standard says no entry can be called.
	const check = (name) => {
		if (name === "" || name === "." || name === ".." || /[/\\]/.test(name))
			throw new TypeError(`fake OPFS: "${name}" is not a name`);
	};
	window.FileSystemFileHandle = class FileSystemFileHandle {
		kind = "file";
		#file;
		constructor(name) {
			this.name = name;
			this.#file = new File([], name);
		}
		async getFile() {
			return this.#file;
		}
		async createWritable(options) {
			if (options?.keepExistingData) fail("NotSupportedError"); // the app never asks for it
			const parts = [];
			let open = true;
			const use = () => {
				if (!open) throw new TypeError("fake OPFS: the stream is closed or was aborted");
			};
			return {
				write: async (data) => {
					use();
					parts.push(data.slice());
				},
				close: async () => {
					use();
					open = false;
					this.#file = new File(parts, this.name);
				},
				abort: async () => {
					open = false;
				},
			};
		}
	};
	window.FileSystemDirectoryHandle = class FileSystemDirectoryHandle {
		kind = "directory";
		#children = new Map();
		constructor(name) {
			this.name = name;
		}
		#get(name, Type, create) {
			check(name);
			const found = this.#children.get(name);
			if (found) return found instanceof Type ? found : fail("TypeMismatchError");
			if (!create) fail("NotFoundError");
			const made = new Type(name);
			this.#children.set(name, made);
			return made;
		}
		async getDirectoryHandle(name, options) {
			return this.#get(name, FileSystemDirectoryHandle, options?.create);
		}
		async getFileHandle(name, options) {
			return this.#get(name, FileSystemFileHandle, options?.create);
		}
		async removeEntry(name, options) {
			check(name);
			const found = this.#children.get(name) ?? fail("NotFoundError");
			if (found.kind === "directory" && found.#children.size > 0 && !options?.recursive)
				fail("InvalidModificationError");
			this.#children.delete(name);
		}
		async *entries() {
			yield* [...this.#children];
		}
	};
	const root = new FileSystemDirectoryHandle("");
	Object.defineProperty(navigator, "storage", {
		value: { getDirectory: async () => root, persist: async () => false },
	});
})();
