"""Walking the units group by group (SPEC §4.8): everyone on a task, one person's tasks, one
person's attempts at one task."""

import re

import pytest
from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    changed_setup,
    choose_layout,
    code,
    create_project,
    expect_here,
    join_as,
    read_file,
    reopen_as,
    show_one_field,
    shown_units,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

# The units of e2e/fixtures/attempts.csv, by task, then person, then attempt.
BY_TASK = ["r6", "r2", "r7", "r10", "r8", "r4", "r3", "r9", "r5"]


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def start(page: Page, app_url: str) -> str:
    coder = create_project(page, app_url, fixture="attempts.csv", units=9)
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("task")
        editor.get_by_label("Then group by 2").select_option("person")
        editor.get_by_label("Order").select_option("sorted")
        editor.get_by_label("Sort field 1").select_option("try")
        editor.get_by_label("Layout").select_option("focus")
        show_one_field(editor, "code", "diff-prev")
    # Still on the first unit of the file, which is the second in the new order.
    expect(page.get_by_test_id("position")).to_have_text("2 of 9")
    page.get_by_test_id("position").click()
    page.keyboard.press("ArrowLeft")
    expect(page.get_by_test_id("position")).to_have_text("1 of 9")
    return coder


def choices(page: Page, name: str) -> list[str]:
    """What the list of a field, or of the units, offers."""
    page.get_by_role("button", name=f"Choose {name}:").click()
    options = page.get_by_role("listbox", name=name, exact=True).get_by_role("option")
    expect(options.first).to_be_visible()
    texts = [" ".join(t.split()) for t in options.all_inner_texts()]
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    return texts


def choose(page: Page, name: str, value: str) -> None:
    """Goes to a group by typing its name."""
    page.get_by_role("button", name=f"Choose {name}:").click()
    page.get_by_label(f"Find {name}", exact=True).fill(value)
    page.keyboard.press("Enter")
    expect(page.get_by_role("dialog")).to_have_count(0)


def only(page: Page, name: str, on: bool = True) -> None:
    button = page.get_by_role("button", name=f"Only this {name}", exact=True)
    button.click()
    expect(button).to_have_attribute("aria-pressed", "true" if on else "false")


def step(page: Page, direction: str, name: str) -> None:
    page.get_by_role("button", name=f"{direction} {name}", exact=True).click()


def is_at(page: Page, unit: str) -> None:
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", unit)


def walk(page: Page) -> list[str]:
    """The units from the first to the last, with the → key."""
    total = int(page.get_by_test_id("position").inner_text().split()[-1])
    page.get_by_test_id("position").click()  # out of the fields: keys act on the units
    while not page.get_by_test_id("position").inner_text().startswith("1 of"):
        page.keyboard.press("ArrowLeft")
    seen = []
    for i in range(total):
        expect(page.get_by_test_id("position")).to_have_text(f"{i + 1} of {total}")
        seen.append(page.get_by_test_id("unit").get_attribute("data-unit"))
        page.keyboard.press("ArrowRight")
    return seen


def test_going_on_by_task_person_or_attempt(page: Page, app_url: str) -> None:
    start(page, app_url)
    assert walk(page) == BY_TASK
    # The same person's first attempt at the other task; then another person's.
    choose(page, "task", "1")
    is_at(page, "r8")
    choose(page, "person", "P2")
    is_at(page, "r6")
    expect_here(page, task="1", person="P2")
    # By attempt, by person, by task; after a task's last person comes the next task.
    step(page, "Next", "unit")
    is_at(page, "r2")
    step(page, "Next", "person")
    is_at(page, "r10")
    step(page, "Next", "person")
    is_at(page, "r8")
    step(page, "Next", "person")
    expect_here(page, task="2", person="P2")
    is_at(page, "r3")
    step(page, "Previous", "person")
    is_at(page, "r8")
    # Another task with the same person.
    step(page, "Next", "task")
    expect_here(page, task="2", person="P10")
    is_at(page, "r9")
    expect(page.get_by_role("button", name="Next task")).to_be_disabled()
    step(page, "Previous", "task")
    is_at(page, "r8")
    # The same with the keyboard.
    page.get_by_test_id("position").click()
    for key, unit in [("[", "r10"), ("]", "r8"), ("}", "r9"), ("{", "r8"), ("j", "r4")]:
        page.keyboard.press(key)
        is_at(page, unit)
    # The lists say what there is, and lead to it.
    assert choices(page, "task") == ["1 0/6 coded", "2 0/3 coded"]
    assert choices(page, "person") == ["P2 0/3 coded", "P3 0/1 coded", "P10 0/2 coded"]
    assert choices(page, "unit") == ["0", "1"]
    choose(page, "person", "p3")
    is_at(page, "r10")


def test_the_three_walks(page: Page, app_url: str) -> None:
    start(page, app_url)
    # Everyone on one task.
    only(page, "task")
    assert walk(page) == BY_TASK[:6]
    expect(page.get_by_test_id("filter-chip")).to_contain_text('task is "1"')
    # One person on one task, then the next person on it.
    choose(page, "person", "P2")
    only(page, "person")
    assert walk(page) == ["r6", "r2", "r7"]
    step(page, "Next", "person")
    expect_here(page, task="1", person="P3")
    assert walk(page) == ["r10"]
    step(page, "Next", "person")
    assert walk(page) == ["r8", "r4"]
    expect(page.get_by_role("button", name="Next person")).to_be_disabled()
    # One person's tasks, one after the other.
    only(page, "task", False)
    assert walk(page) == ["r8", "r4", "r9", "r5"]
    # A person without the task is not offered.
    only(page, "task")
    assert choices(page, "person") == ["P2 0/1 coded", "P10 0/2 coded"]
    step(page, "Previous", "person")
    expect_here(page, task="2", person="P2")
    page.get_by_role("button", name="Show all").click()
    expect(page.get_by_test_id("position")).to_have_text("7 of 9")


def test_going_on_to_what_is_not_coded(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Typed")
    for unit in ["r6", "r7"]:
        while page.get_by_test_id("unit").get_attribute("data-unit") != unit:
            step(page, "Next", "unit")
        code(page, "Typed").click()
    expect(page.get_by_test_id("coded")).to_have_text("2 coded")
    assert choices(page, "person")[0] == "P2 2/3 coded"
    assert choices(page, "unit") == ["0 coded ✓", "1", "2 coded ✓"]
    page.get_by_test_id("position").click()
    page.keyboard.press("u")
    is_at(page, "r10")
    # From the last one it goes on at the start, past what is coded.
    page.get_by_test_id("position").click()
    while page.get_by_test_id("position").inner_text() != "9 of 9":
        page.keyboard.press("ArrowRight")
    page.get_by_role("button", name="Next uncoded").click()
    is_at(page, "r2")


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


def test_staying_within_a_group_never_changes_the_project(page: Page, app_url: str) -> None:
    coder = start(page, app_url)
    saved(page)
    before = read_file(page, f"coders/{coder}.json")
    page.get_by_test_id("position").click()
    for _ in range(5):
        page.keyboard.press("ArrowRight")
    expect(page.get_by_test_id("position")).to_have_text("6 of 9")
    only(page, "person")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("2 of 4")
    # A study value is not left behind in the browser; the place among all units is.
    stored = page.evaluate("JSON.stringify(localStorage)")
    assert "P10" not in stored
    reopen_as(page, "attempts", "Alex")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("6 of 9")
    assert read_file(page, f"coders/{coder}.json") == before
    # Someone else, in another browser, starts with everything from the beginning.
    page.get_by_role("button", name="Close project").click()
    page.evaluate("localStorage.clear()")
    join_as(page, app_url, "Bo")
    expect(page.get_by_test_id("position")).to_have_text("1 of 9")


def test_which_group_comes_first_is_each_coders_choice(page: Page, app_url: str) -> None:
    coder = start(page, app_url)
    saved(page)
    before = read_file(page, f"coders/{coder}.json")
    # Person by person instead of task by task, staying on the unit.
    page.get_by_test_id("position").click()
    page.keyboard.press("ArrowRight")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    page.get_by_role("button", name="Go by person before task").click()
    expect_here(page, person="P2", task="1")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    assert walk(page) == ["r6", "r2", "r7", "r3", "r10", "r8", "r4", "r9", "r5"]
    # It is remembered, as places and not as names, and the project does not change.
    stored = page.evaluate("JSON.stringify(localStorage)")
    assert "person" not in stored
    reopen_as(page, "attempts", "Alex")
    expect_here(page, person="P10", task="2")
    assert read_file(page, f"coders/{coder}.json") == before
    page.get_by_role("button", name="Go by task before person").click()
    assert walk(page) == BY_TASK


def test_the_group_one_stays_in_is_the_scope_elsewhere_and_outlives_its_last_unit(
    page: Page, app_url: str
) -> None:
    start(page, app_url)
    choose_layout(page, "list")
    choose(page, "person", "P3")
    only(page, "person")
    expect(page.get_by_test_id("group")).to_have_text("task: 1 · person: P3")
    expect(page.get_by_role("button", name="Select all 1 shown")).to_be_visible()
    page.get_by_role("button", name="Compare", exact=True).click()
    page.get_by_label("Units", exact=True).select_option("view")
    expect(page.get_by_test_id("compare-count")).to_have_text("1 of 1 unit")
    expect(page.get_by_label("Units", exact=True).locator("option:checked")).to_have_text(
        'Units where: person is "P3"'
    )
    page.get_by_role("button", name="Compare", exact=True).click()
    choose_layout(page, "focus")
    expect(page.get_by_test_id("position")).to_have_text("1 of 1")
    # When a search leaves nothing of the group, it can still be left.
    page.get_by_label("Search").fill("swap")
    expect(page.get_by_test_id("no-units")).to_be_visible()
    page.get_by_role("button", name='Remove filter: person is "P3"').click()
    expect(page.get_by_test_id("position")).to_have_text("1 of 3")
    expect_here(page, task="2", person="P2")


def test_the_layout_is_each_coders_choice(page: Page, app_url: str) -> None:
    start(page, app_url)
    choose_layout(page, "table")
    assert shown_units(page) == BY_TASK
    reopen_as(page, "attempts", "Alex")
    expect(page.get_by_label("Layout", exact=True)).to_have_value("table")
    assert shown_units(page) == BY_TASK


def test_grouping_fields_swap_and_go_away_in_the_editor(page: Page, app_url: str) -> None:
    start(page, app_url)
    with changed_setup(page) as editor:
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
    expect_here(page, task="1")


def test_a_project_without_groups_offers_to_describe_them(page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="attempts.csv", units=9)
    expect_here(page)
    page.get_by_role("button", name="Group by a column…").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Group by", exact=True).select_option("person")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor).to_have_count(0)
    expect_here(page, person="P2")
    # In a table, going on moves the current row.
    step(page, "Next", "person")
    expect(page.locator("[data-testid=unit][data-unit=r10]")).to_have_class(re.compile("bg-accent"))
