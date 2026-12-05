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
	build: { target: "es2022" },
	server: { strictPort: true },
	test: { include: ["tests/**/*.test.ts"], environment: "node" },
});
