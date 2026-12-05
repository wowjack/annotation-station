import { mount } from "svelte";
import { loadCore } from "$lib/core";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");
if (target === null) {
	throw new Error("index.html has no #app element");
}
await loadCore();
mount(App, { target });
