"""Walking a view group by group (SPEC §4.8): everyone on a task, one person's tasks, one
person's attempts at one task."""

import json

import pytest
from playwright.sync_api import Page, expect

from helpers import create_project, join_as, read_file, reopen_as

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

# The units of e2e/fixtures/attempts.csv, by task, then person, then attempt.
BY_TASK = ["r6", "r2", "r7", "r10", "r8", "r4", "r3", "r9", "r5"]


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def attempts_view(page: Page, name: str, groups: list[str], layout: str = "focus") -> None:
    page.get_by_role("button", name="New view").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Name", exact=True).fill(name)
    editor.get_by_label("Group by", exact=True).select_option(groups[0])
    editor.get_by_label("Then group by 2").select_option(groups[1])
    editor.get_by_label("Order").select_option("sorted")
    editor.get_by_label("Sort field 1").select_option("try")
    editor.get_by_label("Layout").select_option(layout)
    fields = editor.get_by_test_id("view-field")
    while fields.count() > 1:
        fields.last.get_by_role("button", name="Remove").click()
    editor.get_by_label("Field 1", exact=True).select_option("code")
    editor.get_by_label("Renderer 1").select_option("diff-prev")
    editor.get_by_role("button", name="Save as new").click()
    expect(editor).to_have_count(0)


def start(page: Page, app_url: str) -> str:
    coder = create_project(page, app_url, fixture="attempts.csv", units=9)
    attempts_view(page, "By task", ["task", "person"])
    return coder


def picker(page: Page, field: str):
    return page.get_by_role("group", name="Show only").get_by_label(field, exact=True)


def choices(page: Page, field: str) -> list[str]:
    expect(picker(page, field)).to_be_visible()
    return picker(page, field).locator("option").all_inner_texts()


def pick(page: Page, field: str, value: str) -> None:
    option = next(c for c in choices(page, field) if c.split(" –")[0].split(" (")[0] == value)
    picker(page, field).select_option(label=option)


def walk(page: Page) -> list[str]:
    """The units from the first to the last, with the → key."""
    total = int(page.get_by_test_id("position").inner_text().split()[-1])
    page.get_by_test_id("position").click()  # out of the pickers: keys act on the units
    while not page.get_by_test_id("position").inner_text().startswith("1 of"):
        page.keyboard.press("ArrowLeft")
    seen = []
    for i in range(total):
        expect(page.get_by_test_id("position")).to_have_text(f"{i + 1} of {total}")
        seen.append(page.get_by_test_id("unit").get_attribute("data-unit"))
        page.keyboard.press("ArrowRight")
    return seen


def group(page: Page) -> str:
    return page.get_by_test_id("group").inner_text()


def test_the_three_walks(page: Page, app_url: str) -> None:
    start(page, app_url)
    assert walk(page) == BY_TASK
    assert choices(page, "task") == ["All (2)", "1 – 6 units", "2 – 3 units"]
    assert choices(page, "person") == [
        "All (3)",
        "P2 – 4 units",
        "P3 – 1 unit",
        "P10 – 4 units",
    ]
    # Everyone on one task.
    pick(page, "task", "1")
    assert walk(page) == BY_TASK[:6]
    # One person on one task, then the next person on it.
    pick(page, "person", "P2")
    assert walk(page) == ["r6", "r2", "r7"]
    page.get_by_role("button", name="Next person").click()
    assert group(page) == "task: 1 · person: P3"
    assert walk(page) == ["r10"]
    page.get_by_role("button", name="Next person").click()
    assert walk(page) == ["r8", "r4"]
    expect(page.get_by_role("button", name="Next person")).to_be_disabled()
    # One person's tasks, one after the other.
    pick(page, "task", "All")
    assert walk(page) == ["r8", "r4", "r9", "r5"]
    # A person without the chosen task is not offered.
    pick(page, "task", "2")
    assert choices(page, "person") == ["All (2)", "P2 – 1 unit", "P10 – 2 units"]
    page.get_by_role("button", name="Previous person").click()
    assert group(page) == "task: 2 · person: P2"


def test_changes_are_never_shown_against_another_person_or_task(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_test_id("position").click()
    first = {"r6", "r10", "r8", "r3", "r9"}  # of each person on each task
    for i, unit in enumerate(BY_TASK):
        expect(page.get_by_test_id("position")).to_have_text(f"{i + 1} of 9")
        expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", unit)
        whole = page.get_by_text("First in its group: shown whole.")
        expect(whole).to_have_count(1 if unit in first else 0)
        page.keyboard.press("ArrowRight")


def test_picking_keeps_the_unit_and_never_changes_the_shared_view(
    page: Page, app_url: str, context
) -> None:
    coder = start(page, app_url)
    saved(page)
    before = read_file(page, f"coders/{coder}.json")
    view = [v["v"] for v in json.loads(before)["views"].values() if v["v"]["name"] == "By task"]
    assert view[0]["group_by"] == ["task", "person"]
    page.get_by_test_id("position").click()
    for _ in range(5):
        page.keyboard.press("ArrowRight")
    expect(page.get_by_test_id("position")).to_have_text("6 of 9")
    pick(page, "person", "P10")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("2 of 4")
    # A study value is not left behind in the browser; the place in the view is.
    stored = page.evaluate("JSON.stringify(localStorage)")
    assert "P10" not in stored
    reopen_as(page, "attempts", "Alex")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("6 of 9")
    assert read_file(page, f"coders/{coder}.json") == before
    # Someone else sees the whole view.
    bo = context.new_page()
    join_as(bo, app_url, "Bo")
    bo.get_by_label("View", exact=True).select_option(label="By task")
    expect(bo.get_by_test_id("position")).to_have_text("1 of 9")


def test_a_picked_group_is_the_scope_elsewhere_and_outlives_its_last_unit(
    page: Page, app_url: str
) -> None:
    start(page, app_url)
    attempts_view(page, "By person", ["person", "task"], layout="list")
    pick(page, "person", "P3")
    expect(page.get_by_test_id("group")).to_have_text("person: P3 · task: 1")
    expect(page.get_by_role("button", name="Select all 1 in this view")).to_be_visible()
    page.get_by_role("button", name="Compare", exact=True).click()
    page.get_by_label("Units", exact=True).select_option("view")
    expect(page.get_by_test_id("compare-count")).to_have_text("1 of 1 unit")
    expect(page.get_by_label("Units", exact=True).locator("option:checked")).to_have_text(
        'View "By person" where person is "P3"'
    )
    page.get_by_role("button", name="Compare", exact=True).click()
    # The choice carries over to a view that groups by the same field.
    page.get_by_label("View", exact=True).select_option(label="By task")
    expect(page.get_by_test_id("position")).to_have_text("1 of 1")
    # When a search leaves nothing of the group, it can still be left.
    page.get_by_label("Search").fill("swap")
    expect(page.get_by_test_id("no-units")).to_be_visible()
    assert choices(page, "person")[1:] == ["P3 – 0 units", "P2 – 1 unit", "P10 – 2 units"]
    page.get_by_role("button", name="Next person").click()
    expect(page.get_by_test_id("position")).to_have_text("1 of 1")
    assert group(page) == "task: 2 · person: P2"


def test_grouping_fields_swap_and_go_away_in_the_editor(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_role("button", name="Edit view").click()
    editor = page.get_by_role("dialog")
    first, second = (
        editor.get_by_label("Group by", exact=True),
        editor.get_by_label("Then group by 2"),
    )
    first.select_option("person")
    expect(second).to_have_value("task")
    expect(first).to_have_value("person")
    first.select_option("")
    expect(first).to_have_value("task")
    expect(second).to_have_value("")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor).to_have_count(0)
    assert choices(page, "task")[0] == "All (2)"
    expect(page.get_by_test_id("group-picker")).to_have_count(1)
