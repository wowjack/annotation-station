"""Files and sessions in the browser: the exit check of milestone M3 (docs/ROADMAP.md).

Folder mode only exists in Chromium. Two pages of one browser context share the fake
project folder, so they act as two coders on one folder.
"""

import json

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    coder_file,
    create_project,
    join_as,
    list_dir,
    max_stamp,
    open_project,
    read_file,
    sync_now,
    write_file,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

# Replaces `createWritable` so a test can make every write fail until it says otherwise.
FAILING_WRITES = """
window.__failWrites = false;
if (typeof FileSystemFileHandle !== "undefined") {  // absent on the initial about:blank
  const original = FileSystemFileHandle.prototype.createWritable;
  FileSystemFileHandle.prototype.createWritable = function (...args) {
    if (window.__failWrites) {
      return Promise.reject(new DOMException("injected failure", "NoModificationAllowedError"));
    }
    return original.apply(this, args);
  };
}
"""


def coders_table(page: Page):
    """The coder list in Project info (opened if it is not shown)."""
    if page.get_by_test_id("coders").count() == 0:
        page.get_by_role("button", name="Project info").click()
    return page.get_by_test_id("coders")


def test_create_a_project_from_a_fixture(page: Page, app_url: str) -> None:
    me = create_project(page, app_url)
    assert list_dir(page, "data") == ["units.json"]
    project = json.loads(read_file(page, "project.json"))
    assert project["import"]["importer"] == "long-table"
    assert project["import"]["sources"][0]["name"] == "reflections.csv"
    assert coder_file(page, me)["name"]["v"] == "Alex"
    expect(page.get_by_test_id("project-name")).to_have_text("reflections")
    expect(page.get_by_test_id("unit")).to_have_count(3)
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_text("3 units")).to_be_visible()
    expect(page.get_by_test_id("files")).to_contain_text(f"{me}.json")


def test_the_new_project_is_remembered(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    page.get_by_role("button", name="Close project").click()
    page.get_by_role("button", name="reflections", exact=True).click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(page.get_by_label("Alex")).to_be_checked()


def test_a_folder_that_holds_a_project_is_refused_as_a_destination(
    page: Page, app_url: str
) -> None:
    create_project(page, app_url)
    page.get_by_role("button", name="Close project").click()
    page.get_by_role("button", name="New project").click()
    page.get_by_role("button", name="Choose an empty folder").click()
    expect(page.get_by_role("alert")).to_contain_text("already holds a project")
    page.get_by_role("button", name="Open it instead").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()


def test_two_coders_see_each_other_within_10_seconds(context: BrowserContext, app_url: str) -> None:
    alex, bo = context.new_page(), context.new_page()
    create_project(alex, app_url)
    join_as(bo, app_url, "Bo")
    expect(coders_table(bo)).to_contain_text("Alex")
    expect(coders_table(alex)).to_contain_text("Bo", timeout=10_000)

    # Bo renames themselves on another machine; the file arrives through a sync client.
    bo_id = next(n for n in list_dir(alex, "coders") if n.startswith("bo-")).removesuffix(".json")
    doc = coder_file(alex, bo_id)
    doc["name"] = {"t": max_stamp(doc) + 1, "v": "Bo Builder"}
    write_file(alex, f"coders/{bo_id}.json", json.dumps(doc))
    expect(coders_table(alex)).to_contain_text("Bo Builder", timeout=10_000)
    expect(coders_table(bo)).to_contain_text("Bo Builder", timeout=10_000)


def test_a_duplicated_own_file_is_folded_in(page: Page, app_url: str) -> None:
    me = create_project(page, app_url)
    doc = coder_file(page, me)
    doc["units"] = {"r2": {"note": {"t": max_stamp(doc) + 1, "v": "written on the laptop"}}}
    copy = f"{me} (conflicted copy).json"
    write_file(page, f"coders/{copy}", json.dumps(doc))
    sync_now(page)
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    for _ in range(20):
        if "written on the laptop" in read_file(page, f"coders/{me}.json"):
            break
        page.wait_for_timeout(250)
    assert "written on the laptop" in read_file(page, f"coders/{me}.json")
    assert copy in list_dir(page, "coders"), "the app never deletes it"
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("files").get_by_role("row", name=copy)).to_contain_text("redundant")


def test_a_truncated_teammate_file_raises_a_banner_and_recovers(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    create_project(alex, app_url)
    join_as(bo, app_url, "Bo")
    expect(coders_table(alex)).to_contain_text("Bo", timeout=10_000)
    bo.close()
    bo_file = next(n for n in list_dir(alex, "coders") if n.startswith("bo-"))
    full = read_file(alex, f"coders/{bo_file}")
    write_file(alex, f"coders/{bo_file}", full[: len(full) // 2])
    sync_now(alex)
    expect(alex.get_by_test_id("banner-file")).to_contain_text(bo_file)
    expect(coders_table(alex)).to_contain_text("Bo"), "Bo's last valid content stays"
    write_file(alex, f"coders/{bo_file}", full)
    sync_now(alex)
    expect(alex.get_by_test_id("banner-file")).to_have_count(0)


@pytest.mark.parametrize("damage", ["truncated", "newer version"])
def test_a_damaged_own_file_blocks_saving_and_is_left_untouched(
    page: Page, app_url: str, damage: str
) -> None:
    me = create_project(page, app_url)
    path = f"coders/{me}.json"
    full = read_file(page, path)
    if damage == "truncated":
        bad, expected = full[: len(full) // 2], "cannot be read"
    else:
        bad, expected = full.replace('"version": 1', '"version": 2'), "newer version"
    write_file(page, path, bad)
    sync_now(page)
    dialog = page.get_by_role("alertdialog")
    expect(dialog).to_contain_text(expected)
    expect(page.get_by_test_id("save-status")).to_have_text("Saving blocked")
    sync_now(page)
    page.wait_for_timeout(500)
    assert read_file(page, path) == bad, "the file's bytes are untouched"
    dialog.get_by_role("button", name="Continue in this tab").click()
    expect(page.get_by_test_id("banner-blocked")).to_be_visible()
    write_file(page, path, full)  # restored, e.g. from the drive's version history
    sync_now(page)
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    expect(page.get_by_test_id("banner-blocked")).to_have_count(0)


def test_a_second_tab_as_the_same_coder_is_refused(context: BrowserContext, app_url: str) -> None:
    first, second = context.new_page(), context.new_page()
    create_project(first, app_url)
    open_project(second, app_url)
    second.get_by_label("Alex").check()
    second.get_by_role("button", name="Continue").click()
    expect(second.get_by_role("alert")).to_contain_text("already open as Alex in another tab")
    second.get_by_label("I'm new to this project").check()
    second.get_by_label("Your name").fill("Someone else")
    second.get_by_role("button", name="Continue").click()
    expect(second.get_by_test_id("current-coder")).to_have_text("Someone else")


def test_injected_write_failures_raise_and_clear_not_saved(
    context: BrowserContext, app_url: str
) -> None:
    context.add_init_script(FAILING_WRITES)
    page = context.new_page()
    me = create_project(page, app_url)
    page.evaluate("window.__failWrites = true")
    # A copy to fold in makes the app want to write.
    doc = coder_file(page, me)
    doc["units"] = {"r3": {"discuss": {"t": max_stamp(doc) + 1, "v": True}}}
    page.evaluate("window.__failWrites = false")
    write_file(page, f"coders/{me} (copy).json", json.dumps(doc))
    page.evaluate("window.__failWrites = true")
    for _ in range(3):
        sync_now(page)
        page.wait_for_timeout(200)
    expect(page.get_by_test_id("banner-not-saved")).to_contain_text("NoModificationAllowedError")
    expect(page.get_by_test_id("save-status")).to_have_text("Not saved")
    page.evaluate("window.__failWrites = false")
    sync_now(page)
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    expect(page.get_by_test_id("banner-not-saved")).to_have_count(0)
    assert '"discuss"' in read_file(page, f"coders/{me}.json")
