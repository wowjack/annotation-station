"""Files and sessions in the browser: the acceptance criteria of SPEC §2 and §3."""

import json
import re
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    bring_in,
    changed_setup,
    choose_coder,
    coder_file,
    create_project,
    data_file,
    expect_here,
    join_as,
    leave,
    list_dir,
    read_file,
    saved,
    show_one_field,
    zipped_fixture,
)


def test_create_a_project_from_a_fixture(page: Page, app_url: str) -> None:
    me = create_project(page, app_url)
    data = json.loads(read_file(page, data_file(page)))
    assert data["import"]["importer"] == "long-table"
    assert data["import"]["sources"][0]["name"] == "reflections.csv"
    assert coder_file(page, me)["name"]["v"] == "Alex"
    expect(page.get_by_test_id("project-name")).to_have_text("reflections")
    expect(page.get_by_test_id("unit")).to_have_count(3)
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_text("3 units · fields")).to_be_visible()
    expect(page.get_by_test_id("coders")).to_contain_text("Alex (you)")
    expect(page.get_by_test_id("batch")).to_contain_text("reflections.csv")
    expect(page.get_by_test_id("batch")).to_contain_text("3 units, added")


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


def test_whoever_opens_a_project_first_is_not_taken_for_who_sent_it(
    page: Page, app_url: str
) -> None:
    bring_in(page, app_url, zipped_fixture())
    chosen = page.locator("input[name=coder]:checked")
    go_on = page.get_by_role("button", name="Continue")
    expect(page.get_by_label("Ana")).to_be_visible()
    expect(chosen).to_have_count(0)
    expect(go_on).to_be_disabled()
    page.get_by_label("I'm new to this project").check()
    expect(go_on).to_be_disabled()
    name, namesake = page.get_by_label("Your name"), page.get_by_test_id("namesake")
    name.fill("ana ")
    expect(namesake).to_contain_text("a coder called Ana already")
    expect(go_on).to_be_enabled()  # two people can have one name
    name.fill("Cy")
    expect(namesake).to_have_count(0)
    name.press("Enter")
    saved(page)
    leave(page)
    page.get_by_role("button", name=re.compile("^Open (?!project)")).click()
    expect(page.get_by_label("Cy")).to_be_checked()


def test_every_screen_starts_the_keyboard_at_its_title(page: Page, app_url: str) -> None:
    """What was pressed to get there is gone: otherwise one starts over at the top of the page."""

    main = page.get_by_role("main")

    def goes_to(button: str, title: str) -> None:
        page.get_by_role("button", name=button, exact=True).focus()
        page.keyboard.press("Enter")
        expect(main.get_by_role("heading", name=title, exact=True)).to_be_focused()

    def goes_home(button: str) -> None:
        goes_to(button, "Annotation Station")
        # The projects are listed a moment later; until then, every button is off.
        expect(page.get_by_role("button", name="Open reflections")).to_be_enabled()

    create_project(page, app_url)
    goes_home("Close project")
    goes_to("New project", "New project")
    goes_home("Cancel")
    goes_to("Open reflections", "Who are you?")
    page.get_by_role("button", name="Continue").click()
    page.get_by_role("button", name="Project info").click()
    goes_to("Add units from a file…", "Add units from a file")
    goes_to("Cancel", "reflections")


@pytest.mark.skip_browser("webkit")  # its stand-in for storage is not shared between tabs
def test_a_project_is_open_in_one_tab_at_a_time(context: BrowserContext, app_url: str) -> None:
    first, second = context.new_page(), context.new_page()
    create_project(first, app_url)
    second.goto(app_url)
    open_it = second.get_by_role("button", name="Open reflections")
    open_it.click()
    expect(second.get_by_role("alert")).to_contain_text("open in another tab")
    # Switching the coder keeps it; the question who one is does too.
    first.get_by_role("button", name="Switch coder").click()
    expect(first.get_by_role("heading", name="Who are you?")).to_be_visible()
    open_it.click()
    expect(second.get_by_role("alert")).to_contain_text("open in another tab")
    first.get_by_role("button", name="Cancel").click()
    expect(first.get_by_test_id("project")).to_be_visible()
    open_it.click()
    choose_coder(second, "Alex")


# Makes every write fail until the page says otherwise.
FAILING_WRITES = """() => {
  window.__failWrites = true;
  const original = FileSystemFileHandle.prototype.createWritable;
  FileSystemFileHandle.prototype.createWritable = function (...args) {
    if (window.__failWrites) {
      return Promise.reject(new DOMException("injected failure", "QuotaExceededError"));
    }
    return original.apply(this, args);
  };
}"""


def test_changes_that_cannot_be_saved_can_be_downloaded(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    me = create_project(page, app_url)
    page.evaluate(FAILING_WRITES)
    add_node(page, "code", "Joy")
    banner = page.get_by_test_id("banner-not-saved")
    expect(banner).to_contain_text("injected failure")
    expect(page.get_by_test_id("save-status")).to_have_text("Not saved")
    with page.expect_download() as info:
        banner.get_by_role("button", name="Download the project").click()
    info.value.save_as(tmp_path / "study.zip")
    with zipfile.ZipFile(tmp_path / "study.zip") as z:
        assert '"Joy"' in z.read(f"coders/{me}.json").decode()
    assert '"Joy"' not in read_file(page, f"coders/{me}.json")

    page.evaluate("window.__failWrites = false")
    saved(page)
    expect(page.get_by_test_id("banner-not-saved")).to_have_count(0)
    assert '"Joy"' in read_file(page, f"coders/{me}.json")
