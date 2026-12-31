"""Adding the units of another file to a project (SPEC §2.7). What counts as new, and what comes
out, is tested in the core (crates/core/tests/suite/adding.rs)."""

from collections.abc import Callable

import pytest
from playwright.sync_api import Page, expect

from adding_units import FIRST, added, choose, start, table
from helpers import (
    FAILING_WRITES,
    add_node,
    apply,
    bring_in,
    choose_layout,
    finish_merge,
    introduce,
    list_dir,
    others,
    project_file,
    reopen_as,
    saved,
    screen,
    shown_units,
    take_up,
    texts,
)
from merge_screen import counts, listed


@pytest.fixture
def ana(page: Page, app_url: str) -> Page:
    start(page, app_url)
    add_node(page, "code", "Joy")
    apply(page, "Joy", "b")
    saved(page)
    return page


def test_a_longer_file_brings_its_new_units(ana: Page) -> None:
    # The ids are in the same column as in the file before.
    found = choose(ana, "id,text\na,one\nb,two\nc,three\nd,four\n")
    expect(ana.get_by_label("id", exact=True)).to_be_checked()
    assert texts(found) == ["2 units are new.", "2 units are in the project already."]
    first = ana.get_by_role("region", name="The first new units")
    expect(first.get_by_role("row")).to_have_count(3)
    ana.get_by_role("button", name="Add 2 units", exact=True).click()
    added(ana, "2 units were added from more.csv.")
    expect(ana.get_by_test_id("batch")).to_have_count(2)
    expect(ana.get_by_test_id("batch").last).to_contain_text("more.csv")
    # They are Ana's work, which is nowhere else yet.
    expect(ana.get_by_test_id("undownloaded")).to_be_visible()
    screen(ana, "Project info")
    assert shown_units(ana) == ["a", "b", "c", "d"]
    apply(ana, "Joy", "d")
    reopen_as(ana, "study", "Ana")
    assert shown_units(ana) == ["a", "b", "c", "d"]


def test_adding_can_be_undone(ana: Page) -> None:
    choose(ana, "id,text\nc,three\n")
    ana.get_by_role("button", name="Add 1 unit", exact=True).click()
    added(ana, "1 unit was added from more.csv.")
    expect(ana.get_by_test_id("added")).to_be_focused()
    ana.get_by_role("button", name="Undo…").click()
    dialog = ana.get_by_role("dialog")
    dialog.get_by_role("button", name="Go back").click()
    expect(ana.get_by_test_id("batch")).to_have_count(1)
    expect(ana.get_by_test_id("added")).to_have_count(0)
    title = ana.get_by_role("main").get_by_role("heading", name="study", exact=True)
    expect(title).to_be_focused()
    assert len(list_dir(ana, "data")) == 1
    screen(ana, "Merge")
    states = ana.get_by_test_id("earlier")
    expect(states).to_have_count(2)
    expect(states.first).to_contain_text("Before Ana went back to")
    expect(states.last).to_contain_text("Before Ana added units from more.csv")


def test_without_space_nothing_changes(ana: Page) -> None:
    choose(ana, "id,text\nc,three\n")
    ana.evaluate(FAILING_WRITES)
    add = ana.get_by_role("button", name="Add 1 unit", exact=True)
    add.click()
    expect(ana.get_by_role("alert")).to_contain_text("injected failure")
    assert len(list_dir(ana, "data")) == 1
    ana.evaluate("window.__failWrites = false")
    add.click()
    added(ana, "1 unit was added")
    ana.evaluate("window.__failWrites = true")
    ana.get_by_role("button", name="Undo…").click()
    ana.get_by_role("dialog").get_by_role("button", name="Go back").click()
    expect(ana.get_by_role("alert")).to_contain_text("injected failure")
    assert len(list_dir(ana, "data")) == 2


def test_what_the_file_says_otherwise_is_asked(ana: Page) -> None:
    found = choose(ana, "id,text\nb,two and more\nc,three\n")
    assert texts(found) == ["1 unit is new."]
    expect(ana.get_by_role("button", name="Add 1 unit", exact=True)).to_be_disabled()
    changed = ana.get_by_test_id("changed")
    expect(changed).to_contain_text("1 unit is in the project with other values")
    assert texts(changed.locator("mark")) == ["and more"]
    changed.get_by_label("Those in the project").check()
    expect(ana.get_by_role("button", name="Add 1 unit", exact=True)).to_be_enabled()
    changed.get_by_label("Those in the file").check()
    ana.get_by_role("button", name="Add 1 unit and update 1 unit", exact=True).click()
    added(ana, "1 unit was added from more.csv, and 1 unit got other values.")
    screen(ana, "Project info")
    assert shown_units(ana) == ["a", "b", "c"]
    row = ana.locator("[data-testid=unit][data-unit=b]")
    expect(row).to_contain_text("two and more")
    expect(row).to_contain_text("Joy")


def test_units_that_are_there_under_another_id_are_asked_about(page: Page, app_url: str) -> None:
    start(page, app_url, ids=None)
    assert shown_units(page) == ["r2", "r3"]
    found = choose(page, FIRST)
    # Without ids, nobody can say which row is which, but these say the same.
    assert texts(found) == ["0 units are new."]
    page.get_by_label("id", exact=True).check()
    repeated = page.get_by_test_id("repeated")
    expect(repeated).to_contain_text("2 units have exactly the values of a unit in the project")
    expect(repeated.get_by_role("cell", name="two")).to_be_visible()
    repeated.get_by_label("Yes, do not add them again").check()
    expect(page.get_by_role("button", name="Add 0 units", exact=True)).to_be_disabled()
    repeated.get_by_label("No, add them too").check()
    page.get_by_role("button", name="Add 2 units", exact=True).click()
    added(page, "2 units were added from more.csv.")
    screen(page, "Project info")
    assert shown_units(page) == ["r2", "r3", "a", "b"]


def test_a_file_with_nothing_new_or_that_cannot_be_read(ana: Page) -> None:
    found = choose(ana, FIRST)
    assert texts(found) == ["0 units are new.", "2 units are in the project already."]
    expect(ana.get_by_role("button", name="Add 0 units", exact=True)).to_be_disabled()
    expect(ana.get_by_role("main")).to_contain_text("There is nothing to add.")
    ana.set_input_files("#source-file", table("id,text\na,one\na,two\n"))
    expect(ana.get_by_test_id("preview-error")).to_contain_text("a")
    ana.get_by_role("button", name="Cancel").click()
    expect(ana.get_by_test_id("batch")).to_have_count(1)


def test_two_people_add_the_same_file(
    ana: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    bo = new_browser()
    bring_in(bo, app_url, project_file(ana))
    introduce(bo, "Bo")
    choose_layout(bo, "table")
    for page in (ana, bo):
        found = choose(page, "text\nthree\nfour\n")
        assert texts(found)[0] == "2 units are new."
        page.get_by_role("button", name="Add 2 units", exact=True).click()
        added(page, "2 units were added")
        screen(page, "Project info")
    units = shown_units(ana)
    assert units == shown_units(bo)
    assert len(units) == 4
    add_node(bo, "code", "Relief")
    apply(bo, "Relief", units[3])

    take_up(ana, project_file(bo))
    counts(ana, "4 to take in · 0 left out")
    assert ("batch", "in") in listed(ana)
    finish_merge(ana, "4 changes came in.")
    screen(ana, "Merge")
    assert shown_units(ana) == units
    expect(others(ana, units[3])).to_contain_text("Relief")
