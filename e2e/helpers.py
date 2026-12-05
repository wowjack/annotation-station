"""Steps shared by the end-to-end tests: creating and opening projects through the UI,
and reading or changing files in the fake project folder as other programs would."""

import json
from pathlib import Path

from playwright.sync_api import Page, expect

FIXTURES = Path(__file__).parent / "fixtures"
FOLDER = "e2e-project"  # the OPFS directory the fake picker returns (conftest.py)

# Runs in the page; the folder is the one `showDirectoryPicker` returns.
_FILE_JS = """async ([folder, path, mode, content]) => {
  let dir = await (await navigator.storage.getDirectory()).getDirectoryHandle(folder);
  const parts = path.split("/");
  const name = parts.pop();
  for (const p of parts) dir = await dir.getDirectoryHandle(p, { create: mode === "write" });
  if (mode === "list") {
    const out = [];
    for await (const [n, h] of (await dir.getDirectoryHandle(name)).entries()) {
      if (h.kind === "file") out.push(n);
    }
    return out.sort();
  }
  const handle = await dir.getFileHandle(name, { create: mode === "write" });
  if (mode === "read") return await (await handle.getFile()).text();
  const w = await handle.createWritable();
  await w.write(content);
  await w.close();
  return null;
}"""


def read_file(page: Page, path: str) -> str:
    return page.evaluate(_FILE_JS, [FOLDER, path, "read", None])


def write_file(page: Page, path: str, content: str) -> None:
    page.evaluate(_FILE_JS, [FOLDER, path, "write", content])


def list_dir(page: Page, path: str) -> list[str]:
    return page.evaluate(_FILE_JS, [FOLDER, path, "list", None])


def sync_now(page: Page) -> None:
    """Runs a sync cycle at once, as the app does when its window regains focus."""
    page.evaluate("window.dispatchEvent(new Event('focus'))")


def create_project(page: Page, app_url: str, your_name: str = "Alex") -> str:
    """Creates a project from the fixture through the wizard; returns the coder id."""
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.get_by_role("button", name="Choose an empty folder").click()
    expect(page.get_by_test_id("destination")).to_have_text(FOLDER)
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    expect(page.get_by_test_id("preview-total")).to_contain_text("3 units")
    page.get_by_label("Your name").fill(your_name)
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    coders = list_dir(page, "coders")
    assert len(coders) == 1, coders
    return coders[0].removesuffix(".json")


def open_project(page: Page, app_url: str) -> None:
    """Opens the project folder through the home screen, up to the identity picker."""
    page.goto(app_url)
    page.get_by_role("button", name="Open project folder").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()


def join_as(page: Page, app_url: str, name: str) -> None:
    open_project(page, app_url)
    page.get_by_label("I'm new to this project").check()
    page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")


def coder_file(page: Page, coder: str) -> dict:
    return json.loads(read_file(page, f"coders/{coder}.json"))


def max_stamp(doc: dict) -> int:
    """The highest stamp anywhere in a coder document."""
    stamps = []

    def walk(v):
        if isinstance(v, dict):
            if "t" in v and "v" in v:
                stamps.append(v["t"])
            for x in v.values():
                walk(x)

    walk(doc)
    return max(stamps)
