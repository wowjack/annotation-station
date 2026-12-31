"""Steps shared by the end-to-end tests: creating and opening projects through the UI, letting
one coder after the other work in a browser, and reading or changing the files the app keeps."""

import io
import json
import re
import zipfile
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

from playwright.sync_api import FilePayload, FloatRect, Locator, Page, expect

FIXTURES = Path(__file__).parent / "fixtures"

# Runs in the page, on the only project kept in this browser (web/ARCHITECTURE.md §10).
_FILE_JS = """async ([path, mode, content]) => {
  // The app may be writing the file right now; reading or writing it then fails briefly.
  for (let attempt = 0; ; attempt++) {
    try {
      return await once();
    } catch (e) {
      const busy = ["NotReadableError", "NoModificationAllowedError"].includes(e.name);
      if (!busy || attempt === 20) throw e;
      await new Promise((r) => setTimeout(r, 50));
    }
  }
  async function once() {
    const root = await navigator.storage.getDirectory();
    const projects = await root.getDirectoryHandle("projects");
    const kept = [];
    for await (const [, handle] of projects.entries()) kept.push(handle);
    if (kept.length !== 1) throw new Error(`${kept.length} projects are kept in this browser`);
    let dir = kept[0];
    const create = mode === "write";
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
    try {
      await w.write(content);
    } catch (e) {
      await w.abort().catch(() => {});
      throw e;
    }
    await w.close();
    return null;
  }
}"""


# Makes every write fail until the page says otherwise.
FAILING_WRITES = """() => {
  const failing = window.__failWrites !== undefined;
  window.__failWrites = true;
  if (failing) return; // it is there already
  const original = FileSystemFileHandle.prototype.createWritable;
  FileSystemFileHandle.prototype.createWritable = function (...args) {
    if (window.__failWrites) {
      return Promise.reject(new DOMException("injected failure", "QuotaExceededError"));
    }
    return original.apply(this, args);
  };
}"""


# Notes which files the page writes, moves or removes, by name.
RECORD_WRITES = """() => {
  window.__touched = [];
  for (const [type, method] of [["FileSystemFileHandle", "createWritable"],
      ["FileSystemDirectoryHandle", "removeEntry"], ["FileSystemHandle", "remove"],
      ["FileSystemFileHandle", "move"]]) {
    const original = window[type]?.prototype[method];
    if (!original) continue;
    window[type].prototype[method] = function (...args) {
      window.__touched.push(method === "createWritable" ? this.name : `${method} ${this.name}`);
      return original.apply(this, args);
    };
  }
}"""


def read_file(page: Page, path: str) -> str:
    return page.evaluate(_FILE_JS, [path, "read", None])


def write_file(page: Page, path: str, content: str) -> None:
    """Changes a file behind the app's back, which notices when it opens the project."""
    page.evaluate(_FILE_JS, [path, "write", content])


def list_dir(page: Page, path: str) -> list[str]:
    return page.evaluate(_FILE_JS, [path, "list", None])


def data_file(page: Page) -> str:
    """Where the units of the project are, which were all imported together."""
    [name] = list_dir(page, "data")
    return f"data/{name}"


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")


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
    page.set_input_files("#source-file", FIXTURES / fixture)
    expect(page.get_by_test_id("preview-total")).to_contain_text(f"{units} units")
    if layout is not None:
        page.locator("#setup-layout").select_option(layout)
    page.get_by_label("Your name").fill(your_name)
    page.get_by_role("button", name="Create project").click()
    page.get_by_role("dialog").get_by_role("button", name="Later").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    saved(page)
    coders = coder_files(page)
    assert len(coders) == 1, coders
    return coders[0].removesuffix(".json")


def coder_files(page: Page) -> list[str]:
    """The files in coders/ that count (not the browser's swap files)."""
    return [
        n for n in list_dir(page, "coders") if n.endswith(".json") and not n.startswith((".", "~"))
    ]


def coder_called(page: Page, name: str) -> str:
    """The id of the coder with this name, which starts with it."""
    (file,) = [n for n in coder_files(page) if n.startswith(f"{name.lower()}-")]
    return file.removesuffix(".json")


def bring_in(page: Page, app_url: str, file: FilePayload | Path) -> None:
    """Opens a project file from the home screen, up to the question who one is."""
    if not page.url.startswith(app_url):
        page.goto(app_url)
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()
    page.set_input_files("#project-file", file)
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()


def choose_coder(page: Page, name: str) -> None:
    """Answers it with somebody the project knows."""
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    page.get_by_label(name).check()
    page.get_by_role("button", name="Continue").click()
    saved(page)


def open_fixture(page: Page, app_url: str, coder: str = "Ana") -> None:
    """Opens the export fixture, which Ana and Bo coded, as one of them."""
    bring_in(page, app_url, zipped_fixture())
    choose_coder(page, coder)


def leave(page: Page) -> None:
    """Closes the project, which the home screen then lists."""
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_test_id("project").first).to_be_visible()


def switch_to(page: Page, name: str) -> None:
    """Lets another coder of the project go on in this browser."""
    page.get_by_role("button", name="Switch coder").click()
    choose_coder(page, name)


def introduce(page: Page, name: str) -> None:
    """Answers the question who one is with somebody who is new to the project."""
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    page.get_by_label("I'm new to this project").check()
    page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Continue").click()
    saved(page)


def join_as(page: Page, name: str) -> None:
    """Lets somebody go on in this browser who is new to the project."""
    page.get_by_role("button", name="Switch coder").click()
    introduce(page, name)


def coder_file(page: Page, coder: str) -> dict:
    return json.loads(read_file(page, f"coders/{coder}.json"))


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
    wanted = opened.get_by_role("menuitem", name=item, exact=True)
    if mouse:
        button.click()
        wanted.click()
        return
    button.focus()
    page.keyboard.press("Enter")
    expect(page.locator("[role=menu][data-state=open]:focus-within")).to_have_count(1)
    expect(wanted).to_be_enabled()
    entries = opened.get_by_role("menuitem", disabled=False)
    names = texts(entries)
    # The menu has the focus itself, not its first entry, if the mouse moved while it opened.
    # Browsers also say so when the page changes under a mouse that rests, as where a dialog closed.
    if opened.locator("[role=menuitem]:focus").count() == 0:
        page.keyboard.press("ArrowDown")
    expect(entries.first).to_be_focused()
    # The arrows go from one entry that can be chosen to the next.
    for _ in range(names.index(item)):
        page.keyboard.press("ArrowDown")
    expect(wanted).to_be_focused()
    page.keyboard.press("Enter")


def node_action(page: Page, name: str, action: str, mouse: bool = False) -> None:
    """Chooses an action from a node's menu (by keyboard unless `mouse`)."""
    menu(page, f"Actions for {name}", action, mouse)


def code(page: Page, name: str):
    """The panel button that applies a code."""
    return node(page, name).get_by_test_id("apply-code")


def apply(page: Page, name: str, *units: str) -> None:
    """Codes units through the table's checkboxes."""
    for u in units:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    code(page, name).click()
    page.get_by_role("button", name="Clear selection").click()


def open_picker(page: Page) -> None:
    """Opens the code picker with `c` and waits until typing reaches its search box."""
    page.keyboard.press("c")
    expect(page.get_by_label("Find a code")).to_be_focused()


def download(page: Page, button: str) -> tuple[str, bytes]:
    """Clicks a download button; returns the file's name and content."""
    with page.expect_download() as info:
        page.get_by_role("button", name=button, exact=True).click()
    return info.value.suggested_filename, Path(info.value.path()).read_bytes()


def open_export(page: Page) -> Locator:
    """Opens the Export dialog, whose button also says when there is something to download."""
    page.get_by_role("button", name=re.compile("^Export")).click()
    dialog = page.get_by_role("dialog")
    expect(dialog.get_by_role("heading", name="Export")).to_be_visible()
    return dialog


def project_file(page: Page) -> FilePayload:
    """The project as its file, to be chosen in another browser."""
    dialog = open_export(page)
    name, content = download(page, "Download project")
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    return {"name": name, "mimeType": "application/zip", "buffer": content}


def open_merge(page: Page) -> None:
    """Opens the merge viewer, if it is closed."""
    button = page.get_by_role("banner").get_by_role("button", name="Merge")
    if button.get_attribute("aria-pressed") == "false":
        button.click()


def take_up(page: Page, file: FilePayload) -> None:
    """Chooses a project file to be merged."""
    open_merge(page)
    page.set_input_files("#merge-file", file)


def finish_merge(page: Page, came: str) -> None:
    """Merges, and checks what the app says came in."""
    page.get_by_role("main").get_by_role("button", name="Merge", exact=True).click()
    expect(page.get_by_test_id("last-merge")).to_contain_text(came)


def reopen_as(page: Page, project: str, coder: str) -> None:
    """Closes the project and opens it again from the home screen as `coder`."""
    leave(page)
    page.get_by_role("button", name=f"Open {project}", exact=True).click()
    choose_coder(page, coder)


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
    expect(fields.first).to_be_visible()
    for left in reversed(range(1, fields.count())):
        fields.last.get_by_role("button", name="Remove").click()
        expect(fields).to_have_count(left)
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


def zipped(name: str, files: dict[str, bytes]) -> FilePayload:
    """These files as a .zip to choose in the app."""
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path, content in files.items():
            z.writestr(path, content)
    return {"name": name, "mimeType": "application/zip", "buffer": made.getvalue()}


def fixture_files(around: str = "") -> dict[str, bytes]:
    """The files of the export fixture, or everything in a folder of this name with them."""
    root = Path(__file__).parents[1] / "crates/core/tests/fixtures/export/project"
    return {
        f"{around}{path.relative_to(root)}{'' if path.is_file() else '/'}": (
            path.read_bytes() if path.is_file() else b""
        )
        for path in sorted(root.rglob("*"))
        if path.is_file() or around
    }


def zipped_fixture(around: str = "") -> FilePayload:
    """The export fixture as a project file, or as a folder of this name zipped by hand."""
    return zipped("study.zip", fixture_files(around))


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
    """Chooses a code or group in a filter, the first of that name; names are indented by depth."""
    select = menu.get_by_label("Code", exact=True).last
    option = select.locator("option").filter(has_text=re.compile(rf"^\s*{re.escape(name)}$"))
    select.select_option(attribute(option.first, "value"))


def filter_by_code(page: Page, name: str, by: str, has: bool = True) -> None:
    """Adds a filter on a code in the coding of `by`, as the menu calls them."""
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="A specific code").click()
        row = menu.get_by_test_id("filter").last
        choose_code(row, name)
        row.get_by_label("From").select_option(label=by)
        row.get_by_label("Codes").select_option("has" if has else "lacks")


def attribute(of: Locator, name: str) -> str:
    """An attribute that must be there."""
    value = of.get_attribute(name)
    assert value is not None, f"no {name}"
    return value


def box(of: Locator) -> FloatRect:
    """Where something is that must be on the page."""
    found = of.bounding_box()
    assert found is not None, "not on the page"
    return found


def press_until(page: Page, key: str, at: Locator, text: str, most: int) -> None:
    """Presses a key until `at` says `text`, `most` times at most. After each it must change."""
    for _ in range(most):
        now = at.inner_text()
        if now == text:
            return
        page.keyboard.press(key)
        expect(at).not_to_have_text(now)
    expect(at).to_have_text(text)


def texts(found: Locator) -> list[str]:
    """What each of them says, without the line break that WebKit ends some with."""
    return [text.strip() for text in found.all_inner_texts()]


def shown_units(page: Page) -> list[str]:
    return page.get_by_test_id("unit").evaluate_all("els => els.map(e => e.dataset.unit)")


def my_codings(page: Page, coder: str) -> dict[str, dict]:
    """The `codes` registers in a coder's file, by unit."""
    units = coder_file(page, coder).get("units", {})
    return {u: r["codes"] for u, r in units.items() if "codes" in r}


def screen(page: Page, name: str) -> None:
    """Opens or closes what takes the place of the units."""
    page.get_by_role("banner").get_by_role("button", name=name).click()


def edit(page: Page, name: str, field: str, text: str) -> None:
    """Writes the name or description of a code or group anew."""
    node_action(page, name, "Edit…")
    page.get_by_label(field, exact=True).fill(text)
    page.get_by_role("button", name="Save").click()
    expect(page.get_by_role("dialog")).to_have_count(0)


def delete(page: Page, name: str) -> None:
    node_action(page, name, "Delete…")
    dialog = page.locator("[role=dialog], [role=alertdialog]")
    dialog.get_by_role("button", name="Delete").click()
    expect(dialog).to_have_count(0)


def agree(page: Page, unit: str, name: str) -> None:
    """Sets the consensus of a unit to what a coder said."""
    screen(page, "Compare")
    row = page.locator(f"[data-testid=compare-row][data-unit='{unit}']")
    row.get_by_role("button", name=f"Use {name}'s").click()
    expect(row.get_by_test_id("consensus-by")).to_be_visible()
    screen(page, "Compare")


def others(page: Page, unit: str) -> Locator:
    """The codes of the others on a unit of the table."""
    return page.locator(f"[data-testid=unit][data-unit='{unit}']").get_by_test_id("other-codes")


def results(page: Page) -> dict[str, bytes]:
    """What comes out for a paper."""
    dialog = open_export(page)
    made = dict(download(page, f"Download {what}") for what in ["Codes", "Codebook"])
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    screen(page, "Agreement")
    expect(page.get_by_test_id("agreement")).to_be_visible()
    name, made_too = download(page, "Download CSV")
    screen(page, "Agreement")
    return made | {name: made_too}


def independently(page: Page, on: bool = True) -> None:
    """Turns the setting on or off."""
    screen(page, "Project info")
    page.get_by_label("Units are coded independently").set_checked(on)
    screen(page, "Project info")


def show_code(page: Page, renderer: str, language: str) -> None:
    """Shows the code of each unit in a list, grouped by student and in time order."""
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("student")
        editor.get_by_label("Order").select_option("sorted")
        editor.get_by_label("Sort field 1").select_option("timestamp")
        editor.get_by_label("Layout").select_option("list")
        show_one_field(editor, "code", renderer, language)
