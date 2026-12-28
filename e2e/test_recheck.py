"""Units to look at again after the codebook or their values changed (SPEC §4.12). Which units that
are, for every kind of change, is tested in the core (crates/core/tests/suite/recheck.rs)."""

from collections.abc import Callable

from playwright.sync_api import Locator, Page, expect

from helpers import (
    add_node,
    apply,
    choose_layout,
    code,
    create_project,
    filter_menu,
    finish_merge,
    node_action,
    open_fixture,
    project_file,
    reopen_as,
    saved,
    shown_units,
    switch_to,
    take_up,
    texts,
)
from test_add_units import choose, start
from test_merge import delete, edit, screen


def waiting(page: Page) -> Locator:
    """What the codebook panel says of all units that are to re-check."""
    return page.get_by_test_id("recheck-count")


def notice(page: Page) -> Locator:
    """What it says of the unit one looks at, or of those that are selected."""
    return page.get_by_test_id("recheck")


def reasons(page: Page) -> list[str]:
    """What changed since the unit was coded, without by whom and when."""
    expect(notice(page).get_by_role("listitem").first).to_be_visible()
    changed = notice(page).get_by_test_id("changed-code")
    return [" ".join(line.split("\n")[:2]) for line in texts(changed)]


def what_changed(page: Page) -> Locator:
    """Opens the list of everything that changed."""
    page.get_by_role("button", name="What changed…").click()
    dialog = page.get_by_role("dialog", name="What changed since you coded")
    expect(dialog).to_be_visible()
    return dialog


def select(page: Page, *units: str) -> None:
    for unit in units:
        page.get_by_label(f"Select unit {unit}", exact=True).click()


def test_units_are_re_checked_one_after_the_other(page: Page, app_url: str) -> None:
    create_project(page, app_url, "Ana")
    add_node(page, "code", "Joy")
    units = shown_units(page)
    apply(page, "Joy", *units)
    expect(page.get_by_test_id("selected")).to_have_count(0)
    expect(waiting(page)).to_have_count(0)

    # A new code can fit any of them.
    add_node(page, "code", "Relief")
    edit(page, "Relief", "Description", "Glad that it is over")
    expect(waiting(page)).to_contain_text("3 units to re-check.")
    dialog = what_changed(page)
    changes = dialog.get_by_test_id("what-changed").get_by_role("listitem")
    expect(changes).to_have_count(1)
    for part in ["Relief", "is new", "you, ", "Glad that it is over", "3 units"]:
        expect(changes).to_contain_text(part)
    dialog.get_by_role("button", name="Go through the units").click()
    expect(dialog).to_have_count(0)
    expect(page.get_by_test_id("filter-chip")).to_contain_text("to re-check")
    assert shown_units(page) == units

    # One looks at the first one: the codes stand, or do not after all.
    assert reasons(page) == ["Relief is new"]
    expect(notice(page)).to_contain_text("Glad that it is over")
    page.keyboard.press("s")
    expect(notice(page)).to_contain_text("You said that your codes are still right.")
    expect(waiting(page)).to_contain_text("2 units")
    notice(page).get_by_role("button", name="Undo").click()
    assert reasons(page) == ["Relief is new"]
    notice(page).get_by_role("button", name="Still right").click()
    # The same button takes it back, also from the keyboard.
    expect(notice(page).get_by_role("button", name="Undo")).to_be_focused()

    # The next one gets the new code. Nobody has to say that it is right then.
    page.keyboard.press("ArrowDown")
    assert reasons(page) == ["Relief is new"]
    code(page, "Relief").click()
    expect(notice(page)).to_have_count(0)
    expect(waiting(page)).to_contain_text("1 unit to re-check.")
    # They stay on the screen until one moves on.
    assert shown_units(page) == units

    # All that is left at once, and back.
    what_changed(page).get_by_role("button", name="All are still right").click()
    expect(waiting(page)).to_have_count(0)
    undo = notice(page).get_by_role("button", name="Undo")
    expect(undo).to_be_focused()
    page.keyboard.press("Enter")
    expect(waiting(page)).to_contain_text("1 unit to re-check.")
    page.get_by_role("button", name="Show all").click()
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="To re-check").click()
    assert shown_units(page) == units[2:]

    # It is kept with the project, and what changes later makes them wait again.
    saved(page)
    reopen_as(page, "reflections", "Ana")
    expect(waiting(page)).to_contain_text("1 unit to re-check.")
    delete(page, "Relief")
    expect(waiting(page)).to_contain_text("1 unit to re-check.")
    page.locator(f"[data-testid=unit][data-unit='{units[1]}']").click(position={"x": 60, "y": 5})
    assert reasons(page) == ["Relief is deleted"]


def test_a_merge_tells_what_to_look_at_again(
    page: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    ana, bo = page, new_browser()
    for browser, name in [(ana, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
    edit(bo, "Frustration", "Description", "Annoyed by the tool")
    edit(bo, "Joy", "Name", "Happiness")
    delete(bo, "=1+1")
    node_action(bo, "Ambivalent", "Merge into…")
    bo.get_by_label("Merge into").select_option(label="Happiness")
    bo.get_by_role("dialog").get_by_role("button", name="Merge").click()
    # Bo knows what they renamed, but may have to think about the rest.
    expect(waiting(bo)).to_contain_text("2 units to re-check.")

    take_up(ana, project_file(bo))
    finish_merge(ana, "came in.")
    expect(waiting(ana)).to_have_count(0)
    ana.get_by_role("button", name="Re-check 5 units").click()
    assert shown_units(ana) == ["r1", "r2", "r,3", "r4", "r5"]
    expected = {
        "r1": ["Frustration is described anew"],
        "r2": ["Happiness has a new name", "Frustration is described anew"],
        "r,3": ["Happiness has a new name"],
        "r4": ["=1+1 is deleted"],
        "r5": ["Happiness has a new name", 'Ambivalent is merged into "Happiness"'],
    }
    for unit, changes in expected.items():
        expect(ana.get_by_test_id("here")).to_have_text(unit)
        assert reasons(ana) == changes
        expect(notice(ana)).to_contain_text("Bo, ")
        ana.keyboard.press("ArrowDown")
    ana.keyboard.press("ArrowUp")

    # Several at once.
    select(ana, "r1", "r2", "r4")
    expect(notice(ana)).to_contain_text("All 3 selected units are to re-check.")
    notice(ana).get_by_role("button", name="Still right").click()
    expect(notice(ana)).to_contain_text("You said that your codes on 3 units are still right.")
    expect(waiting(ana)).to_contain_text("2 units to re-check.")
    select(ana, "r5")
    expect(notice(ana)).to_contain_text("1 of the 4 selected units is to re-check.")
    ana.get_by_role("button", name="Clear selection").click()

    # Nobody else has anything of that: it is one's own list.
    take_up(bo, project_file(ana))
    expect(bo.get_by_test_id("nothing-new")).to_be_visible()
    screen(bo, "Merge")
    expect(waiting(bo)).to_contain_text("2 units to re-check.")
    switch_to(ana, "Bo")
    expect(waiting(ana)).to_contain_text("2 units to re-check.")


def test_a_unit_with_other_values_is_to_re_check(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Joy")
    page.locator("[data-testid=unit][data-unit=b]").click(position={"x": 60, "y": 5})
    page.keyboard.press("0")
    saved(page)
    choose(page, "id,text\na,one more\nb,twelve\n")
    page.get_by_test_id("changed").get_by_label("Those in the file").check()
    page.get_by_role("button", name="Update 2 units", exact=True).click()
    expect(page.get_by_test_id("added")).to_be_visible()
    screen(page, "Project info")
    # Only the one that was coded, though nothing applied to it.
    expect(waiting(page)).to_contain_text("1 unit to re-check.")
    dialog = what_changed(page)
    expect(dialog.get_by_role("listitem")).to_contain_text("The text of units changed")
    dialog.get_by_role("button", name="Go through the unit").click()
    assert shown_units(page) == ["b"]
    changed = notice(page).get_by_test_id("changed-values")
    expect(changed).to_contain_text("its text changed, with more.csv.")
    expect(changed).to_contain_text("text was: two")
    page.keyboard.press("s")
    expect(waiting(page)).to_have_count(0)
