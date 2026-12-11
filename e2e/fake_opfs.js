// An in-memory origin-private file system for Playwright's Linux WebKit, which has none
// (docs/ROADMAP.md, spike S2). It lets projects in the browser run on WebKit's engine, and says
// nothing about how Safari itself stores files: that is the manual check in TESTING.md.
// The content is lost when the page reloads. Injected by conftest.py before the app loads.
(() => {
	const fail = (name) => {
		throw new DOMException(`fake OPFS: ${name}`, name);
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
		async createWritable() {
			const parts = [];
			return {
				write: async (data) => void parts.push(data.slice()),
				close: async () => {
					this.#file = new File(parts, this.name);
				},
				abort: async () => {},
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
