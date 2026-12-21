"""Projects in the browser: the acceptance criteria of SPEC §11 (milestone M9), on Firefox and
WebKit. Playwright's WebKit has no private file system, so there the app runs on an
in-memory stand-in (fake_opfs.js); what Safari itself does is a manual check (TESTING.md).
"""

import io
import json
import shutil
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Browser, BrowserContext, Page, expect

from conftest import FAKE_FOLDER_PICKER, FAKE_OPFS
from helpers import FIXTURES, add_node, choose_layout, code, node, write_file

pytestmark = [pytest.mark.skip_browser("chromium"), pytest.mark.usefixtures("working_copies")]

PROJECT = Path(__file__).parents[1] / "crates/core/tests/fixtures/export/project"
FILES = ["project.json", "data/units.json", "coders/ana-0001.json", "coders/bo-0002.json"]
NAME = 'Café notes, "pilot"'
CHANGED = "You have changes that are not downloaded."
UNCHANGED = "Nothing of yours has changed since your last download."


@pytest.fixture
def folder(tmp_path: Path) -> Path:
    """The fixture project as a folder on disk."""
    return Path(shutil.copytree(PROJECT, tmp_path / "study"))


def content(folder: Path) -> dict[str, bytes]:
    return {
        str(p.relative_to(folder)): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()
    }


def bundle(folder: Path, to: Path) -> Path:
    with zipfile.ZipFile(to, "w") as z:
        for path in FILES:
            z.write(folder / path, path)
    return to


def home(page: Page, app_url: str) -> None:
    page.goto(app_url)
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()


def choose_coder(page: Page, name: str) -> None:
    """Opens the project as `name`, in the table: these tests code through its checkboxes."""
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    page.get_by_label(name).check()
    page.get_by_role("button", name="Continue").click()
    saved(page)
    choose_layout(page, "table")


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def close(page: Page) -> None:
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()


def status(page: Page, text: str) -> None:
    """Whether there is something to download, on the Export button and in its dialog."""
    expect(page.get_by_test_id("undownloaded")).to_have_count(1 if text == CHANGED else 0)
    page.get_by_role("button", name="Export").click()
    expect(page.get_by_test_id("download-status")).to_have_text(text)
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)


def download(page: Page, button: str) -> tuple[str, bytes]:
    with page.expect_download() as info:
        page.get_by_role("button", name=button, exact=True).click()
    return info.value.suggested_filename, Path(info.value.path()).read_bytes()


def download_my_file(page: Page) -> tuple[str, bytes]:
    page.get_by_role("button", name="Export").click()
    made = download(page, "Download my coder file")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    return made


def apply_joy(page: Page) -> None:
    """Adds the code Joy to unit r1, which Ana coded with Frustration only."""
    page.get_by_label("Select unit r1", exact=True).click()
    code(page, "Joy").click()
    expect(my_chips(page, "r1")).to_contain_text("Joy")


def my_chips(page: Page, unit: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit}']").get_by_test_id("my-codes")


def test_work_goes_from_a_folder_through_a_download_into_a_shared_folder(
    page: Page, browser: Browser, browser_name: str, app_url: str, folder: Path
) -> None:
    before = content(folder)
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    status(page, UNCHANGED)
    expect(my_chips(page, "r1")).not_to_contain_text("Joy")
    apply_joy(page)
    status(page, CHANGED)
    name, mine = download_my_file(page)
    status(page, UNCHANGED)
    assert name == "ana-0001.json"
    assert json.loads(mine)["units"]["r1"]["codes"]["v"] == ["c_0000000001", "c_0000000002"]
    assert content(folder) == before, "the chosen folder is only read"

    # The file replaces Ana's in a folder that someone has open in place.
    with browser.new_context() as shared:
        if browser_name == "webkit":
            shared.add_init_script(path=FAKE_OPFS)
        shared.add_init_script(FAKE_FOLDER_PICKER)
        other = shared.new_page()
        other.goto(app_url)
        expect(other.get_by_role("button", name="Open project folder")).to_be_visible()
        for path in FILES:
            write_file(other, path, (folder / path).read_text())
        write_file(other, f"coders/{name}", mine.decode())
        other.get_by_role("button", name="Open project folder").click()
        choose_coder(other, "Ana")
        other.get_by_role("button", name="Export").click()
        expect(other.get_by_role("button", name="Download Codes")).to_be_visible()
        expect(other.get_by_test_id("working-copy")).to_have_count(0)
        other.keyboard.press("Escape")
        expect(my_chips(other, "r1")).to_contain_text("Joy")


def test_an_older_copy_of_the_folder_loses_nothing(
    page: Page, app_url: str, folder: Path, tmp_path: Path
) -> None:
    home(page, app_url)
    page.set_input_files("#project-bundle", bundle(folder, tmp_path / "study.zip"))
    choose_coder(page, "Ana")
    apply_joy(page)
    add_node(page, "code", "Relief")
    saved(page)
    close(page)
    listed = page.get_by_role("list", name="Projects in this browser")
    expect(listed).to_contain_text("changes not downloaded")

    # The folder as it was, and without Bo's file.
    (folder / "coders/bo-0002.json").unlink()
    page.set_input_files("#project-folder", folder)
    expect(page.get_by_label("Bo")).to_be_visible()
    choose_coder(page, "Ana")
    expect(my_chips(page, "r1")).to_contain_text("Joy")
    expect(node(page, "Relief")).to_be_visible()
    status(page, CHANGED)


def test_opening_again_brings_in_newer_work_of_others(
    page: Page, app_url: str, folder: Path
) -> None:
    bo = folder / "coders/bo-0002.json"
    newer = bo.read_text()
    bo.unlink()
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    expect(page.get_by_label("Ana")).to_be_visible()
    expect(page.get_by_label("Bo")).to_have_count(0)
    page.get_by_role("button", name="Cancel").click()
    bo.write_text(newer)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Bo")
    status(page, UNCHANGED)


def test_opening_again_brings_in_what_the_folder_says_about_the_columns(
    page: Page, app_url: str, folder: Path
) -> None:
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    apply_joy(page)
    saved(page)
    expect(page.get_by_test_id("stepper")).to_have_count(1)
    close(page)
    path = folder / "project.json"
    project = json.loads(path.read_text())
    units = json.loads((folder / "data/units.json").read_text())
    field = units["fields"][0]
    show = {"field": field, "renderer": "code", "options": {"language": "python"}, "table": True}
    project["version"] = "2.0"
    project["setup"] = {
        "group_by": [field],
        "order": {"kind": "source"},
        "show": [show],
        "codes": None,
        "layout": "table",
        "page_size": 50,
    }
    path.write_text(json.dumps(project))
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    expect(page.get_by_test_id("stepper")).to_have_count(2)
    expect(page.get_by_test_id("code").first).to_be_visible()
    expect(my_chips(page, "r1")).to_contain_text("Joy")


def test_creating_a_project_ends_by_offering_its_file(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    home(page, app_url)
    page.get_by_role("button", name="New project").click()
    expect(page.get_by_label("In a folder")).to_have_count(0)
    expect(page.get_by_role("button", name="Choose an empty folder")).to_have_count(0)
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    expect(page.get_by_test_id("preview-total")).to_contain_text("3 units")
    page.get_by_label("Your name").fill("Alex")
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_role("dialog")).to_contain_text("only in this browser")
    name, made = download(page, "Download the project")
    expect(page.get_by_role("dialog")).to_have_count(0)
    assert name == "reflections.zip"
    with zipfile.ZipFile(io.BytesIO(made)) as z:
        paths = z.namelist()
    assert paths[:2] == ["project.json", "data/units.json"]
    assert len(paths) == 3
    status(page, UNCHANGED)
    saved(page)
    close(page)

    # The bundle is enough to go on elsewhere.
    page.get_by_role("button", name="Remove reflections from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(page.get_by_role("list", name="Projects in this browser")).to_have_count(0)
    (tmp_path / name).write_bytes(made)
    page.set_input_files("#project-bundle", tmp_path / name)
    choose_coder(page, "Alex")
    status(page, UNCHANGED)


def test_removing_warns_about_changes_that_were_not_downloaded(
    page: Page, app_url: str, folder: Path
) -> None:
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    apply_joy(page)
    status(page, CHANGED)
    close(page)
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
    page: Page, app_url: str, folder: Path
) -> None:
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    # Asking the page is what the browser does; whether it then shows its own prompt is its
    # business (it needs a user gesture, for example).
    asks = "!window.dispatchEvent(new Event('beforeunload', { cancelable: true }))"
    assert page.evaluate(asks) is False
    apply_joy(page)
    saved(page)
    status(page, CHANGED)
    assert page.evaluate(asks) is True
    download_my_file(page)
    status(page, UNCHANGED)
    assert page.evaluate(asks) is False


def test_files_that_are_not_a_usable_project_are_named(
    page: Page, app_url: str, folder: Path, tmp_path: Path
) -> None:
    home(page, app_url)
    (tmp_path / "photos").mkdir()
    (tmp_path / "photos/a.txt").write_text("x")
    page.set_input_files("#project-folder", tmp_path / "photos")
    expect(page.get_by_role("alert")).to_contain_text("not an Annotation Station project")
    (tmp_path / "not.zip").write_text("x")
    page.set_input_files("#project-bundle", tmp_path / "not.zip")
    expect(page.get_by_role("alert")).not_to_contain_text("not an Annotation Station project")
    expect(page.get_by_role("alert")).to_be_visible()
    (folder / "coders/bo-0002.json").write_text("{ damaged")
    page.set_input_files("#project-folder", folder)
    expect(page.get_by_test_id("skipped")).to_contain_text("coders/bo-0002.json")


def test_only_safari_warns_that_it_deletes_stored_data(
    page: Page, browser_name: str, app_url: str, folder: Path
) -> None:
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    page.get_by_role("button", name="Export").click()
    expect(page.get_by_test_id("working-copy")).to_contain_text("Your work is kept in this browser")
    warning = page.get_by_test_id("eviction")
    if browser_name == "webkit":
        expect(warning).to_contain_text("after seven days without use")
    else:
        expect(warning).to_have_count(0)


@pytest.mark.only_browser("firefox")
def test_the_working_copy_survives_a_reload_and_is_one_tab_per_import(
    context: BrowserContext, app_url: str, folder: Path
) -> None:
    """Needs real storage, which Playwright's WebKit lacks."""
    page = context.new_page()
    home(page, app_url)
    page.set_input_files("#project-folder", folder)
    choose_coder(page, "Ana")
    apply_joy(page)
    saved(page)
    page.reload()
    page.get_by_role("button", name=f"Open {NAME}").click()
    choose_coder(page, "Ana")
    expect(my_chips(page, "r1")).to_contain_text("Joy")
    status(page, CHANGED)

    other = context.new_page()
    home(other, app_url)
    other.set_input_files("#project-folder", folder)
    expect(other.get_by_role("alert")).to_contain_text("open in another tab")
    close(page)
    other.set_input_files("#project-folder", folder)
    choose_coder(other, "Ana")
    expect(my_chips(other, "r1")).to_contain_text("Joy")
