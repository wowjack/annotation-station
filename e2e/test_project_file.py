"""Projects as one .zip file, the way they are saved and passed on (SPEC §3.1, §11), and what
the home screen says about each. In all three browsers: in Chromium too, where the app can
also work in a folder."""

import io
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Browser, Page, expect

from conftest import FAKE_OPFS
from helpers import FIXTURES, add_node, code, zipped_fixture

pytestmark = pytest.mark.usefixtures("working_copies")


def open_file(page: Page, app_url: str, file: dict | Path) -> None:
    if not page.url.startswith(app_url):
        page.goto(app_url)
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()
    page.set_input_files("#project-bundle", file)
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def close(page: Page) -> None:
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_test_id("progress").first).to_be_visible()


def new_project(page: Page, app_url: str, name: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    # Units are coded through the table's checkboxes.
    page.locator("#setup-layout").select_option("table")
    page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Create project").click()


def download(page: Page, button: str, to: Path) -> Path:
    with page.expect_download() as info:
        page.get_by_role("button", name=button, exact=True).click()
    info.value.save_as(to)
    return to


def progress(page: Page) -> dict[str, str]:
    """How far each coder of the only project on the home screen is."""
    rows = page.get_by_role("list", name="Coders of").get_by_role("listitem")
    return dict(filter(None, text.split("\n")) for text in rows.all_inner_texts())


def code_unit(page: Page, n: int, name: str) -> None:
    page.get_by_test_id("unit").nth(n).get_by_role("checkbox").click()
    code(page, name).click()
    page.keyboard.press("Escape")
    expect(page.get_by_test_id("unit").nth(n).get_by_test_id("my-codes")).to_contain_text(name)
    page.get_by_test_id("unit").nth(n).get_by_role("checkbox").click()


def test_a_project_goes_back_and_forth_as_a_file(
    page: Page, browser: Browser, browser_name: str, app_url: str, tmp_path: Path
) -> None:
    new_project(page, app_url, "Alex")
    expect(page.get_by_role("dialog")).to_contain_text("only in this browser")
    first = download(page, "Download the project", tmp_path / "first.zip")
    with browser.new_context() as elsewhere:
        if browser_name == "webkit":
            elsewhere.add_init_script(path=FAKE_OPFS)
        bo = elsewhere.new_page()
        open_file(bo, app_url, first)
        bo.get_by_label("I'm new to this project").check()
        bo.get_by_label("Your name").fill("Bo")
        bo.get_by_role("button", name="Continue").click()
        add_node(bo, "code", "Relief")
        code_unit(bo, 0, "Relief")
        code_unit(bo, 1, "Relief")
        saved(bo)
        bo.get_by_role("button", name="Export").click()
        second = download(bo, "Download project", tmp_path / "second.zip")

    # Alex has gone on in the meantime. Bo's file adds to that.
    add_node(page, "code", "Worry")
    code_unit(page, 1, "Worry")
    saved(page)
    close(page)
    assert progress(page) == {"Alex": "33%"}
    open_file(page, app_url, second)
    page.get_by_label("Alex").check()
    page.get_by_role("button", name="Continue").click()
    expect(code(page, "Relief")).to_be_visible()
    expect(code(page, "Worry")).to_be_visible()
    close(page)
    assert progress(page) == {"Alex": "33%", "Bo": "66%"}
    # Both coded one unit: it counts once.
    expect(page.get_by_test_id("progress")).to_contain_text("66% coded")
    expect(page.get_by_test_id("progress")).to_contain_text("2 of 3 units")
    expect(page.get_by_test_id("project")).to_contain_text("2 codes in the codebook")


def test_the_home_screen_saves_a_project_as_a_file(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    new_project(page, app_url, "Alex")
    page.get_by_role("button", name="Later").click()
    saved(page)
    close(page)
    card = page.get_by_test_id("project")
    expect(card).to_contain_text("changes not downloaded")
    made = download(page, "Download reflections", tmp_path / "x.zip")
    expect(card).not_to_contain_text("changes not downloaded")
    with zipfile.ZipFile(io.BytesIO(made.read_bytes())) as z:
        assert z.namelist()[:2] == ["project.json", "data/units.json"]
        assert len(z.namelist()) == 3

    # Removing offers it too, while there is something to lose.
    page.get_by_role("button", name="Open reflections").click()
    page.get_by_role("button", name="Continue").click()
    add_node(page, "code", "Worry")
    saved(page)
    close(page)
    page.get_by_role("button", name="Remove reflections from this browser").click()
    download(page, "Download the project", tmp_path / "y.zip")
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(card).not_to_contain_text("changes not downloaded")
    page.get_by_role("button", name="Remove reflections from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(card).to_have_count(0)


def test_a_dialog_fits_a_small_window(page: Page, app_url: str) -> None:
    open_file(page, app_url, zipped_fixture())
    page.get_by_label("Ana").check()
    page.get_by_role("button", name="Continue").click()
    saved(page)
    page.set_viewport_size({"width": 1000, "height": 500})
    page.get_by_role("button", name="Export").click()
    box = page.get_by_role("dialog").bounding_box()
    assert box is not None
    assert box["y"] >= 0
    assert box["y"] + box["height"] <= 500
    page.get_by_role("button", name="Download my coder file").scroll_into_view_if_needed()
    expect(page.get_by_role("button", name="Download my coder file")).to_be_in_viewport()


def test_a_project_folder_zipped_by_hand_opens(page: Page, app_url: str) -> None:
    open_file(page, app_url, zipped_fixture("study/"))
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_test_id("progress")).to_contain_text("of 6 units")
    assert list(progress(page)) == ["Ana", "Bo"]


@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
def test_a_damaged_project_is_named_and_can_be_removed(page: Page, app_url: str) -> None:
    open_file(page, app_url, zipped_fixture())
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_test_id("progress")).to_be_visible()
    page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      const projects = await root.getDirectoryHandle("projects");
      for await (const [, project] of projects.entries()) {
        const data = await project.getDirectoryHandle("data");
        const file = await (await data.getFileHandle("units.json")).createWritable();
        await file.write("{");
        await file.close();
      }
    }""")
    page.reload()
    expect(page.get_by_test_id("unreadable")).to_contain_text("cannot be read")
    page.get_by_role("button", name="from this browser").click()
    page.get_by_role("button", name="Remove", exact=True).click()
    expect(page.get_by_test_id("project")).to_have_count(0)


@pytest.mark.only_browser("chromium")
def test_a_folder_without_access_is_listed_without_details(page: Page, app_url: str) -> None:
    """As after a restart of the browser, when it has to ask for access again."""
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_be_visible()
    page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      const handle = await root.getDirectoryHandle("shared", { create: true });
      const db = await new Promise((resolve, reject) => {
        const request = indexedDB.open("annotation-station", 1);
        request.onupgradeneeded = () =>
          request.result.createObjectStore("recent-projects", { keyPath: "projectId" });
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
      const put = db.transaction("recent-projects", "readwrite").objectStore("recent-projects")
        .put({ projectId: "p_0000000001", name: "Shared", handle, lastOpened: 1 });
      await new Promise((resolve) => (put.onsuccess = resolve));
      db.close();
    }""")
    page.add_init_script(
        "FileSystemDirectoryHandle.prototype.queryPermission = async () => 'prompt';"
        "FileSystemDirectoryHandle.prototype.requestPermission = async () => 'denied';"
    )
    page.reload()
    card = page.get_by_test_id("project")
    expect(card).to_contain_text('Folder "shared"')
    expect(card).to_contain_text("asks you for access")
    page.get_by_role("button", name="Open Shared").click()
    expect(page.get_by_role("alert")).to_contain_text("did not allow access")
    page.get_by_role("button", name="Forget Shared").click()
    expect(card).to_have_count(0)
