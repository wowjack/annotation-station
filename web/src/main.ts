import { mount } from "svelte";
import { loadCore } from "$lib/core";
import { followTheme } from "$lib/theme";
import { installDefaultPolicy } from "$lib/trusted-types";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");
if (target === null) {
	throw new Error("index.html has no #app element");
}
installDefaultPolicy();
followTheme();
await loadCore();
mount(App, { target });
