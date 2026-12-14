"""Steps shared by the end-to-end tests: creating and opening projects through the UI,
and reading or changing files in the fake project folder as other programs would."""

import io
import json
import re
import zipfile
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from playwright.sync_api import Locator, Page, expect

FIXTURES = Path(__file__).parent / "fixtures"
FOLDER = "e2e-project"  # the OPFS directory the fake picker returns (conftest.py)

# Runs in the page; the folder is the one `showDirectoryPicker` returns.
_FILE_JS = """async ([folder, path, mode, content]) => {
  // The app may be writing the file right now; reading then fails briefly.
  for (let attempt = 0; ; attempt++) {
    try {
      return await once();
    } catch (e) {
      if (e.name !== "NotReadableError" || attempt === 20) throw e;
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  async function once() {
  const create = mode === "write";
  let dir = await (await navigator.storage.getDirectory()).getDirectoryHandle(folder, { create });
  const parts = path.split("/");
  const name = parts.pop();
  for (const p of parts) dir = await dir.getDirectoryHandle(p, { create });
  if (mode === "list") {
    const out = [];
    for await (const [n, h] of (await dir.getDirectoryHandle(name)).entries()) {
      if (h.kind === "file") out.push(n);
    }
    return out.sort();
  }
  const handle = await dir.getFileHandle(name, { create });
  if (mode === "read") return await (await handle.getFile()).text();
  const w = await handle.createWritable();
  await w.write(content);
  await w.close();
  return null;
  }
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


def choose_folder(page: Page) -> None:
    """In the wizard: the project goes into the fake folder, not into the browser."""
    page.get_by_label("In a folder").check()
    page.get_by_role("button", name="Choose an empty folder").click()


def create_project(
    page: Page,
    app_url: str,
    your_name: str = "Alex",
    fixture: str = "reflections.csv",
    units: int = 3,
    layout: str | None = "table",
) -> str:
    """Creates a project from a fixture through the wizard; returns the coder id. Most tests
    look at several units, so everybody starts with the table unless `layout` says otherwise
    (`None`: the wizard's default)."""
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    choose_folder(page)
    expect(page.get_by_test_id("destination")).to_have_text(FOLDER)
    page.set_input_files("#source-file", FIXTURES / fixture)
    expect(page.get_by_test_id("preview-total")).to_contain_text(f"{units} units")
    if layout is not None:
        page.locator("#setup-layout").select_option(layout)
    page.get_by_label("Your name").fill(your_name)
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    coders = coder_files(page)
    assert len(coders) == 1, coders
    return coders[0].removesuffix(".json")


def coder_files(page: Page) -> list[str]:
    """The files in coders/ that count (not the browser's swap files)."""
    return [
        n for n in list_dir(page, "coders") if n.endswith(".json") and not n.startswith((".", "~"))
    ]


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


def add_node(page: Page, kind: str, name: str, inside: str | None = None) -> None:
    """Adds a code or group: at top level with the panel's buttons (mouse), or inside a
    group with the group's "+" (keyboard)."""
    if inside is None:
        page.get_by_role("button", name=f"+ {kind.capitalize()}").click()
    else:
        menu(page, f"Add inside {inside}", f"{kind.capitalize()}…")
    page.get_by_label("Name", exact=True).fill(name)
    page.get_by_role("button", name="Create").click()
    expect(page.locator("[role=dialog]")).to_have_count(0)
    expect(node(page, name).last).to_be_visible()


def node(page: Page, name: str):
    """A row of the codebook panel."""
    return page.get_by_test_id("node").filter(has=page.get_by_text(name, exact=True))


def menu(page: Page, trigger: str, item: str, mouse: bool = False) -> None:
    """Opens the menu behind the button labeled `trigger` and chooses `item`."""
    button = page.get_by_role("button", name=trigger, exact=True)
    opened = page.locator("[role=menu][data-state=open]")
    if mouse:
        button.click()
        opened.get_by_role("menuitem", name=item, exact=True).click()
    else:
        button.focus()
        page.keyboard.press("Enter")
        opened.get_by_role("menuitem", name=item, exact=True).focus()
        page.keyboard.press("Enter")


def node_action(page: Page, name: str, action: str, mouse: bool = False) -> None:
    """Chooses an action from a node's menu (by keyboard unless `mouse`)."""
    menu(page, f"Actions for {name}", action, mouse)


def code(page: Page, name: str):
    """The panel button that applies a code."""
    return node(page, name).get_by_test_id("apply-code")


def open_picker(page: Page) -> None:
    """Opens the code picker with `c` and waits until typing reaches its search box."""
    page.keyboard.press("c")
    expect(page.get_by_label("Find a code")).to_be_focused()


def reopen_as(page: Page, project: str, coder: str) -> None:
    """Closes the project and opens it again from the home screen as `coder`."""
    page.get_by_role("button", name="Close project").click()
    page.get_by_role("button", name=f"Open {project}", exact=True).click()
    page.get_by_label(coder).check()
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")


@contextmanager
def changed_setup(page: Page) -> Iterator[Locator]:
    """Opens the editor of the project's setup, and saves it and goes back to the units."""
    page.get_by_role("button", name="Project info").click()
    page.get_by_role("button", name="Change…").click()
    editor = page.get_by_role("dialog")
    yield editor
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor).to_have_count(0)
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_label("Layout", exact=True)).to_be_visible()


def show_one_field(form: Page | Locator, field: str, renderer: str, language: str = "") -> None:
    """Makes a setup form show one field only."""
    fields = form.get_by_test_id("shown-field")
    while fields.count() > 1:
        fields.last.get_by_role("button", name="Remove").click()
    form.get_by_label("Field 1", exact=True).select_option(field)
    form.get_by_label("Renderer 1").select_option(renderer)
    if language:
        fields.get_by_label("Language").select_option(language)


def choose_layout(page: Page, layout: str) -> None:
    page.get_by_label("Layout", exact=True).select_option(layout)


def stepper(page: Page, name: str) -> Locator:
    """The part of the bar below the units for a grouping field, or for the `unit`."""
    return page.get_by_test_id("navigation").get_by_role("group", name=name, exact=True)


def expect_here(page: Page, **values: str) -> None:
    """Checks which group one is in, outermost first."""
    names = page.get_by_test_id("stepper").evaluate_all("els => els.map(e => e.ariaLabel)")
    assert names == [*values, "unit"]
    for name, value in values.items():
        expect(stepper(page, name).get_by_test_id("here")).to_have_text(value)


def zipped_fixture(around: str = "") -> dict:
    """The export fixture as a project file, or as a folder of this name zipped by hand."""
    root = Path(__file__).parents[1] / "crates/core/tests/fixtures/export/project"
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path in sorted(root.rglob("*")):
            if path.is_file() or around:
                z.write(path, f"{around}{path.relative_to(root)}")
    return {"name": "study.zip", "mimeType": "application/zip", "buffer": made.getvalue()}


@contextmanager
def filter_menu(page: Page) -> Iterator[Locator]:
    """Opens the filter menu, and closes it again."""
    page.get_by_role("button", name=re.compile(r"^Filter( \(\d+\))?$")).click()
    menu = page.get_by_role("dialog", name="Filter")
    expect(menu).to_be_visible()
    yield menu
    page.keyboard.press("Escape")
    expect(menu).to_have_count(0)


def choose_code(menu: Locator, name: str) -> None:
    """Chooses a code or group in a filter; their names are indented by depth."""
    select = menu.get_by_label("Code", exact=True).last
    option = select.locator("option").filter(has_text=re.compile(rf"^\s*{re.escape(name)}$"))
    select.select_option(option.get_attribute("value"))


def filter_by_code(page: Page, name: str, by: str, has: bool = True) -> None:
    """Adds a filter on a code in the coding of `by`, as the menu calls them."""
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="A specific code").click()
        row = menu.get_by_test_id("filter").last
        choose_code(row, name)
        row.get_by_label("From").select_option(label=by)
        row.get_by_label("Codes").select_option("has" if has else "lacks")


def shown_units(page: Page) -> list[str]:
    return page.get_by_test_id("unit").evaluate_all("els => els.map(e => e.dataset.unit)")


def my_codings(page: Page, coder: str) -> dict[str, dict]:
    """The `codes` registers in a coder's file, by unit."""
    units = coder_file(page, coder).get("units", {})
    return {u: r["codes"] for u, r in units.items() if "codes" in r}
