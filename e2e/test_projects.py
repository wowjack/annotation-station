"""Files and sessions in the browser: the acceptance criteria of SPEC §2 and §3."""

import json

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    changed_setup,
    coder_file,
    create_project,
    expect_here,
    join_as,
    leave,
    list_dir,
    read_file,
    saved,
    show_one_field,
)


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


def describe(page: Page) -> None:
    """Fills in the wizard's step on the columns: attempts in order, as Python code."""
    page.get_by_label("Group by", exact=True).select_option("task")
    page.get_by_label("Then group by 2").select_option("person")
    page.get_by_label("Order").select_option("sorted")
    page.get_by_label("Sort field 1").select_option("try")
    page.get_by_label("Layout").select_option("focus")
    show_one_field(page, "code", "code", "python")


def test_a_project_says_itself_what_its_columns_are_for(page: Page, app_url: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "attempts.csv")
    describe(page)
    # Other unit ids, with none that work on the way: the fields are the same, so it stays.
    for column in ["person", "task", "try"]:
        page.get_by_label(column, exact=True).check()
    expect(page.get_by_test_id("preview-total")).to_contain_text("9 units")
    expect(page.get_by_label("Then group by 2")).to_have_value("person")
    page.get_by_label("Your name").fill("Alex")
    page.get_by_role("button", name="Create project").click()
    page.get_by_role("button", name="Later").click()
    saved(page)

    # It is in the project, not in the file of the person who made it.
    before = read_file(page, "project.json")
    setup = json.loads(before)["setup"]
    assert (setup["group_by"], setup["layout"]) == (["task", "person"], "focus")
    assert setup["order"] == {"kind": "sorted", "keys": [{"field": "try", "descending": False}]}
    assert [(f["field"], f["renderer"]) for f in setup["show"]] == [("code", "code")]
    (alex,) = [n for n in list_dir(page, "coders") if n.startswith("alex-")]
    assert "setup" not in json.loads(read_file(page, f"coders/{alex}"))

    # Everybody starts with it, not only who made it.
    expect(page.get_by_test_id("position")).to_have_text("1 of 9")
    page.evaluate("localStorage.clear()")
    join_as(page, "Bo")
    expect(page.get_by_test_id("unit")).to_be_visible()
    expect_here(page, task="1", person="P2")

    # Changing it in the app leaves the project file alone; the change counts.
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("person")
    expect_here(page, person="P2", task="1")
    saved(page)
    assert read_file(page, "project.json") == before


def test_the_setup_starts_over_when_the_data_has_other_fields(page: Page, app_url: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "attempts.csv")
    describe(page)
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    expect(page.get_by_label("Group by", exact=True)).to_have_value("")
    expect(page.get_by_test_id("shown-field")).to_have_count(3)


def test_the_new_project_is_remembered(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    leave(page)
    page.get_by_role("button", name="Open reflections").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(page.get_by_label("Alex")).to_be_checked()


@pytest.mark.skip_browser("webkit")  # its stand-in for storage is not shared between tabs
def test_a_second_tab_as_the_same_coder_is_refused(context: BrowserContext, app_url: str) -> None:
    first, second = context.new_page(), context.new_page()
    create_project(first, app_url)
    second.goto(app_url)
    second.get_by_role("button", name="Open reflections").click()
    second.get_by_label("Alex").check()
    second.get_by_role("button", name="Continue").click()
    expect(second.get_by_role("alert")).to_contain_text("already open as Alex in another tab")


# Makes every write fail until the page says otherwise.
FAILING_WRITES = """() => {
  window.__failWrites = true;
  const original = FileSystemFileHandle.prototype.createWritable;
  FileSystemFileHandle.prototype.createWritable = function (...args) {
    if (window.__failWrites) {
      return Promise.reject(new DOMException("injected failure", "NoModificationAllowedError"));
    }
    return original.apply(this, args);
  };
}"""


def test_injected_write_failures_raise_and_clear_not_saved(page: Page, app_url: str) -> None:
    me = create_project(page, app_url)
    page.evaluate(FAILING_WRITES)
    add_node(page, "code", "Joy")
    expect(page.get_by_test_id("banner-not-saved")).to_contain_text(
        "NoModificationAllowedError", timeout=20_000
    )
    expect(page.get_by_test_id("save-status")).to_have_text("Not saved")
    page.evaluate("window.__failWrites = false")
    saved(page)
    expect(page.get_by_test_id("banner-not-saved")).to_have_count(0)
    assert '"Joy"' in read_file(page, f"coders/{me}.json")
