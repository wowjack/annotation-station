"""Files and sessions in the browser: the exit check of milestone M3 (docs/ROADMAP.md).

Folder mode only exists in Chromium. Two pages of one browser context share the fake
project folder, so they act as two coders on one folder.
"""

import json

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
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


def describe_view(page: Page, name: str, groups: list[str], layout: str) -> None:
    """Fills in the wizard's view that is shown: attempts in order, as Python code."""
    page.get_by_label("View name").fill(name)
    page.get_by_label("Group by", exact=True).select_option(groups[0])
    if len(groups) > 1:
        page.get_by_label("Then group by 2").select_option(groups[1])
    page.get_by_label("Order").select_option("sorted")
    page.get_by_label("Sort field 1").select_option("try")
    page.get_by_label("Layout").select_option(layout)
    fields = page.get_by_test_id("view-field")
    while fields.count() > 1:
        fields.last.get_by_role("button", name="Remove").click()
    page.get_by_label("Field 1", exact=True).select_option("code")
    page.get_by_label("Renderer 1").select_option("code")


def test_a_project_says_itself_what_to_look_at(page: Page, app_url: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.get_by_role("button", name="Choose an empty folder").click()
    page.set_input_files("#source-file", FIXTURES / "attempts.csv")
    expect(page.get_by_label("View name")).to_have_value("All units")
    describe_view(page, "Walk", ["task", "person"], "focus")
    page.get_by_role("button", name="Add a view").click()
    expect(page.get_by_label("View name")).to_have_value("Walk (copy)")
    describe_view(page, "By person", ["person"], "list")
    page.get_by_label("Then group by 2").select_option("")
    page.get_by_role("button", name="Add a view").click()
    page.get_by_role("button", name="Remove this view").click()
    # Other unit ids, with none that work on the way: the fields are the same, so the views stay.
    for column in ["person", "task", "try"]:
        page.get_by_label(column, exact=True).check()
    expect(page.get_by_test_id("preview-total")).to_contain_text("9 units")
    expect(page.get_by_label("View", exact=True).locator("option")).to_have_text(
        ["1. Walk", "2. By person"]
    )
    page.get_by_label("Your name").fill("Alex")
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")

    # They are in the project, not in the file of the person who made it.
    before = read_file(page, "project.json")
    views = [v["view"] for v in json.loads(before)["views"]]
    assert [(v["name"], v["group_by"], v["layout"]) for v in views] == [
        ("Walk", ["task", "person"], "focus"),
        ("By person", "person", "list"),
    ]
    assert views[0]["order"] == {"kind": "sorted", "keys": [{"field": "try", "descending": False}]}
    assert [(f["field"], f["renderer"]) for f in views[0]["fields"]] == [("code", "code")]
    (alex,) = [n for n in list_dir(page, "coders") if n.startswith("alex-")]
    assert json.loads(read_file(page, f"coders/{alex}"))["views"] == {}

    # Everybody starts with the first one, also without Alex's file.
    shown = page.get_by_label("View", exact=True)
    expect(shown.locator("option:checked")).to_have_text("Walk")
    expect(page.get_by_test_id("position")).to_have_text("1 of 9")
    page.get_by_role("button", name="Close project").click()
    page.evaluate("localStorage.clear()")
    join_as(page, app_url, "Bo")
    expect(shown.locator("option:checked")).to_have_text("Walk")
    expect(page.get_by_test_id("group")).to_contain_text("person")

    # Changing a view in the app leaves the project file alone; the change counts.
    page.get_by_role("button", name="Edit view").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Name", exact=True).fill("Bo's walk")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(shown.locator("option")).to_have_text(["Bo's walk", "By person"])
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)
    assert read_file(page, "project.json") == before


def test_views_start_over_when_the_data_has_other_fields(page: Page, app_url: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "attempts.csv")
    describe_view(page, "Walk", ["task"], "focus")
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    expect(page.get_by_label("View name")).to_have_value("All units")
    expect(page.get_by_test_id("view-field")).to_have_count(3)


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
