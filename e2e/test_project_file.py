"""Projects in the browser and as one .zip file, the way they are kept and passed on (SPEC §3.1,
§11), and what the home screen says about each. What Safari itself does with stored projects is
a manual check (TESTING.md)."""

import json
import re
import zipfile
from collections.abc import Callable
from pathlib import Path

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    bring_in,
    choose_coder,
    choose_layout,
    code,
    finish_merge,
    introduce,
    leave,
    open_export,
    open_fixture,
    read_file,
    saved,
    write_file,
    zipped,
    zipped_fixture,
)

NAME = 'Café notes, "pilot"'  # of the export fixture
DATA = "data/d_0000000001.json"  # where its units are
CHANGED = "You have changes that are not downloaded."
UNCHANGED = "Nothing of yours has changed since your last download."


def new_project(page: Page, app_url: str, name: str) -> None:
    """Up to the offer to download it."""
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    # Units are coded through the table's checkboxes.
    page.locator("#setup-layout").select_option("table")
    page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_role("dialog")).to_contain_text("only in this browser")


def download(page: Page, button: str, to: Path) -> Path:
    with page.expect_download() as info:
        page.get_by_role("button", name=button, exact=True).click()
    info.value.save_as(to / info.value.suggested_filename)
    return to / info.value.suggested_filename


def export_project(page: Page, to: Path) -> Path:
    open_export(page)
    made = download(page, "Download project", to)
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    return made


def status(page: Page, text: str) -> None:
    """Whether there is something to download, on the Export button and in its dialog."""
    expect(page.get_by_test_id("undownloaded")).to_have_count(1 if text == CHANGED else 0)
    open_export(page)
    expect(page.get_by_test_id("download-status")).to_have_text(text)
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)


def progress(page: Page) -> dict[str, str]:
    """How far each coder of the only project on the home screen is."""
    expect(page.get_by_test_id("progress")).to_be_visible()  # once the project has been read
    rows = page.get_by_role("list", name="Coders of").get_by_role("listitem")
    return dict(filter(None, text.split("\n")) for text in rows.all_inner_texts())


def code_unit(page: Page, n: int, name: str) -> None:
    unit = page.get_by_test_id("unit").nth(n)
    unit.get_by_role("checkbox").click()
    code(page, name).click()
    page.keyboard.press("Escape")
    expect(unit.get_by_test_id("my-codes")).to_contain_text(name)
    unit.get_by_role("checkbox").click()


def apply_joy(page: Page) -> None:
    """Adds the code Joy to unit r1 of the fixture, which Ana coded with Frustration only."""
    choose_layout(page, "table")
    page.get_by_label("Select unit r1", exact=True).click()
    code(page, "Joy").click()
    expect(my_chips(page, "r1")).to_contain_text("Joy")
    saved(page)


def my_chips(page: Page, unit: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit}']").get_by_test_id("my-codes")


def test_a_project_travels_as_a_file(
    page: Page, new_browser: Callable[[], Page], app_url: str, tmp_path: Path
) -> None:
    new_project(page, app_url, "Alex")
    page.get_by_role("button", name="Later").click()
    add_node(page, "code", "Worry")
    code_unit(page, 1, "Worry")
    first = export_project(page, tmp_path)
    leave(page)
    assert progress(page) == {"Alex": "33%"}

    bo = new_browser()
    bring_in(bo, app_url, first)
    introduce(bo, "Bo")
    add_node(bo, "code", "Relief")
    code_unit(bo, 0, "Relief")
    code_unit(bo, 1, "Relief")
    leave(bo)
    assert progress(bo) == {"Alex": "33%", "Bo": "66%"}
    # Both coded one unit: it counts once.
    expect(bo.get_by_test_id("progress")).to_contain_text("66% coded")
    expect(bo.get_by_test_id("progress")).to_contain_text("2 of 3 units")
    expect(bo.get_by_test_id("project")).to_contain_text("2 codes in the codebook")

    # Alex has the project already: the file is for merging, and touches nothing before that.
    second = download(bo, "Download reflections", tmp_path)
    bring_in(page, app_url, second)
    expect(page.get_by_test_id("will-merge")).to_contain_text(f"what is new in {second.name}")
    page.get_by_role("button", name="Cancel").click()
    assert progress(page) == {"Alex": "33%"}
    bring_in(page, app_url, second)
    choose_coder(page, "Alex")
    # Downloaded on the home screen, it does not say by whom.
    expect(page.get_by_role("heading", name="Merge a file")).to_be_visible()
    finish_merge(page, "4 changes came in.")
    leave(page)
    assert progress(page) == {"Alex": "33%", "Bo": "66%"}


def test_creating_a_project_ends_by_offering_its_file(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    new_project(page, app_url, "Alex")
    made = download(page, "Download the project", tmp_path)
    expect(page.get_by_role("dialog")).to_have_count(0)
    # Named after the project, who made it and the day, and it says so inside.
    day = page.evaluate("new Date().toLocaleDateString('sv')")
    assert made.name == f"reflections-alex-{day}.zip"
    with zipfile.ZipFile(made) as z:
        paths = z.namelist()
        origin = json.loads(z.read("export.json"))
    tops = [path.split("/")[0] for path in paths]
    assert tops == ["project.json", "data", "coders", "export.json"]
    assert paths[2] == f"coders/{origin['by']}.json"
    now = page.evaluate("Date.now()")
    assert now - 60_000 < origin["exported"] <= now
    status(page, UNCHANGED)
    leave(page)

    # The file is enough to go on elsewhere.
    page.get_by_role("button", name="Remove reflections from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(page.get_by_role("list", name="Projects in this browser")).to_have_count(0)
    bring_in(page, app_url, made)
    choose_coder(page, "Alex")
    status(page, UNCHANGED)


def test_the_home_screen_saves_a_project_as_a_file(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    new_project(page, app_url, "Alex")
    page.get_by_role("button", name="Later").click()
    saved(page)
    leave(page)
    card = page.get_by_test_id("project")
    expect(card).to_contain_text("changes not downloaded")
    made = download(page, "Download reflections", tmp_path)
    expect(card).not_to_contain_text("changes not downloaded")
    # Here nobody has said who they are: it names no coder.
    assert re.fullmatch(r"reflections-\d{4}-\d\d-\d\d\.zip", made.name)
    with zipfile.ZipFile(made) as z:
        tops = [path.split("/")[0] for path in z.namelist()]
        assert tops == ["project.json", "data", "coders", "export.json"]
        assert "by" not in json.loads(z.read("export.json"))

    # Removing offers it too, while there is something to lose.
    page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")
    add_node(page, "code", "Worry")
    saved(page)
    leave(page)
    page.get_by_role("button", name="Remove reflections from this browser").click()
    download(page, "Download the project", tmp_path)
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(card).not_to_contain_text("changes not downloaded")
    page.get_by_role("button", name="Remove reflections from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(card).to_have_count(0)


def test_removing_warns_about_changes_that_were_not_downloaded(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    apply_joy(page)
    status(page, CHANGED)
    leave(page)
    remove = page.get_by_role("button", name=f"Remove {NAME} from this browser")
    dialog = page.get_by_role("dialog")
    remove.click()
    expect(dialog.get_by_role("alert")).to_contain_text("Changes by ana-0001 were not downloaded")
    dialog.get_by_role("button", name="Cancel").click()
    expect(page.get_by_role("button", name=f"Open {NAME}")).to_be_visible()
    remove.click()
    dialog.get_by_role("button", name="Remove and lose the changes").click()
    expect(page.get_by_role("list", name="Projects in this browser")).to_have_count(0)
    left = page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      const projects = await root.getDirectoryHandle("projects");
      const names = [];
      for await (const [name] of projects.entries()) names.push(name);
      // The widths of the panels stay: they say nothing about a project.
      return [names, Object.keys(localStorage).filter((k) => !k.startsWith("paneforge:"))];
    }""")
    assert left == [[], []]


def test_closing_the_tab_asks_while_changes_are_not_downloaded(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    open_fixture(page, app_url)
    # Asking the page is what the browser does; whether it then shows its own prompt is its
    # business (it needs a user gesture, for example).
    asks = "!window.dispatchEvent(new Event('beforeunload', { cancelable: true }))"
    assert page.evaluate(asks) is False
    apply_joy(page)
    status(page, CHANGED)
    assert page.evaluate(asks) is True
    export_project(page, tmp_path)
    status(page, UNCHANGED)
    assert page.evaluate(asks) is False


def test_a_file_that_is_no_project_is_refused_with_the_reason(page: Page, app_url: str) -> None:
    page.goto(app_url)
    for file, reason in [
        (zipped("photos.zip", {"a.txt": b"x"}), '"a.txt", which is not part of a project'),
        ({"name": "not.zip", "mimeType": "application/zip", "buffer": b"x"}, "not a readable"),
    ]:
        expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()
        page.set_input_files("#project-file", file)
        expect(page.get_by_role("alert")).to_contain_text(reason)
    expect(page.get_by_test_id("project")).to_have_count(0)


def test_only_safari_warns_that_it_deletes_stored_data(
    page: Page, browser_name: str, app_url: str
) -> None:
    open_fixture(page, app_url)
    open_export(page)
    expect(page.get_by_test_id("download-status")).to_be_visible()
    warning = page.get_by_test_id("eviction")
    if browser_name == "webkit":
        expect(warning).to_contain_text("after seven days without use")
    else:
        expect(warning).to_have_count(0)


def test_a_dialog_fits_a_small_window(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    page.set_viewport_size({"width": 1000, "height": 500})
    open_export(page)
    box = page.get_by_role("dialog").bounding_box()
    assert box is not None
    assert box["y"] >= 0
    assert box["y"] + box["height"] <= 500
    last = page.get_by_role("dialog").get_by_role("button", name=re.compile("^Download")).last
    last.scroll_into_view_if_needed()
    expect(last).to_be_in_viewport()


def test_a_project_folder_zipped_by_hand_opens(page: Page, app_url: str) -> None:
    bring_in(page, app_url, zipped_fixture("study/"))
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_test_id("progress")).to_contain_text("of 7 units")
    assert list(progress(page)) == ["Ana", "Bo"]


@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
def test_a_project_survives_a_reload_and_is_removed_only_when_closed(
    context: BrowserContext, app_url: str
) -> None:
    page, other = context.new_page(), context.new_page()
    open_fixture(page, app_url)
    apply_joy(page)
    page.reload()
    page.get_by_role("button", name=f"Open {NAME}").click()
    choose_coder(page, "Ana")
    expect(my_chips(page, "r1")).to_contain_text("Joy")
    status(page, CHANGED)

    other.goto(app_url)
    other.get_by_role("button", name=f"Remove {NAME} from this browser").click()
    other.get_by_role("button", name="Remove and lose the changes").click()
    expect(other.get_by_role("alert")).to_contain_text("open in another tab")
    assert "c_0000000002" in read_file(page, "coders/ana-0001.json")
    leave(page)
    other.get_by_role("button", name=f"Remove {NAME} from this browser").click()
    other.get_by_role("button", name="Remove and lose the changes").click()
    expect(other.get_by_test_id("project")).to_have_count(0)


@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
def test_a_damaged_project_is_named_and_can_be_removed(page: Page, app_url: str) -> None:
    bring_in(page, app_url, zipped_fixture())
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_test_id("progress")).to_be_visible()
    write_file(page, DATA, "{")
    page.reload()
    expect(page.get_by_test_id("unreadable")).to_contain_text(f"cannot be opened: {DATA}")
    expect(page.get_by_role("button", name=f"Open {NAME}")).to_have_count(0)
    page.get_by_role("button", name="from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(page.get_by_test_id("project")).to_have_count(0)


@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
def test_a_project_from_before_can_be_downloaded_as_it_is_and_removed(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    bring_in(page, app_url, zipped_fixture())
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_test_id("progress")).to_be_visible()
    # As version 1.x left it, with what version 2.0 kept beside it.
    old = read_file(page, "project.json").replace('"version": "3.0"', '"version": 4')
    write_file(page, "project.json", old)
    page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      for await (const [id] of (await root.getDirectoryHandle("projects")).entries()) {
        const kept = await root.getDirectoryHandle("backups", { create: true });
        const project = await kept.getDirectoryHandle(id, { create: true });
        const original = await project.getDirectoryHandle("1.0", { create: true });
        const file = await original.getFileHandle("project.json", { create: true });
        const writable = await file.createWritable();
        await writable.write("as it was");
        await writable.close();
      }
    }""")
    files = {
        path: read_file(page, path)
        for path in [DATA, "coders/ana-0001.json", "coders/bo-0002.json"]
    }
    page.reload()
    expect(page.get_by_test_id("unreadable")).to_contain_text("saved by Annotation Station 1.x")
    made = download(page, f"Download {NAME}", tmp_path)
    with zipfile.ZipFile(made) as z:
        held = {path: z.read(path).decode() for path in z.namelist()}
    assert held == {"project.json": old, **files}
    kept = download(page, f"Download {NAME} as it was in version 1.0", tmp_path)
    assert kept.name.endswith("-version-1.0.zip")
    with zipfile.ZipFile(kept) as z:
        assert {path: z.read(path) for path in z.namelist()} == {"project.json": b"as it was"}

    page.get_by_role("button", name=f"Remove {NAME} from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(page.get_by_test_id("project")).to_have_count(0)
    left = page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      const names = [];
      for (const place of ["projects", "backups"])
        for await (const [name] of (await root.getDirectoryHandle(place)).entries())
          names.push(name);
      return names;
    }""")
    assert left == []
