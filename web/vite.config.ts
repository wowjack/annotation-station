/// <reference types="vitest/config" />
import { fileURLToPath, URL } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
	// GitHub Pages serves the app under the repository name.
	base: "/annotation-station/",
	plugins: [tailwindcss(), svelte()],
	resolve: {
		alias: { $lib: fileURLToPath(new URL("./src/lib", import.meta.url)) },
	},
	build: {
		target: "es2022",
		// The largest chunk is Shiki's C++ grammar (about 800 kB), fetched only when a view
		// shows C++; the app's own bundle stays far below this.
		chunkSizeWarningLimit: 820,
		rolldownOptions: {
			output: {
				// Shiki's chunks are named so, so a test can check from the network log that a
				// project without code renderers never downloads them (docs/ROADMAP.md, M5).
				chunkFileNames: (chunk) =>
					chunk.moduleIds.some((id) =>
						/[\\/]node_modules[\\/](shiki|@shikijs)[\\/]|[\\/]renderers[\\/]shiki\.ts$/.test(id),
					)
						? "assets/shiki-[name]-[hash].js"
						: "assets/[name]-[hash].js",
			},
		},
	},
	server: { strictPort: true },
	test: { include: ["tests/**/*.test.ts"], environment: "node" },
});
