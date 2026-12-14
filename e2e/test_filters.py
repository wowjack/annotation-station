"""Choosing which units to look at (SPEC §4.9), and codes that came with the data (§6.5)."""

import re

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    add_node,
    changed_setup,
    choose_code,
    choose_layout,
    code,
    coder_files,
    create_project,
    filter_by_code,
    filter_menu,
    join_as,
    node,
    node_action,
    read_file,
    reopen_as,
    shown_units,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def chips(page: Page):
    return page.get_by_test_id("filter-chip")


def apply(page: Page, name: str, unit: str) -> None:
    page.locator(f"[data-testid=unit][data-unit='{unit}']").click(position={"x": 60, "y": 5})
    code(page, name).click()


def start(page: Page, app_url: str) -> str:
    """Nine attempts, one at a time in the order of the file, and three codes in a group."""
    coder = create_project(page, app_url, fixture="attempts.csv", units=9)
    add_node(page, "group", "Style")
    add_node(page, "code", "Typed", inside="Style")
    add_node(page, "code", "Empty", inside="Style")
    add_node(page, "code", "Odd")
    return coder


def test_coding_everything_without_a_code_skips_nothing(page: Page, app_url: str) -> None:
    start(page, app_url)
    apply(page, "Typed", "r3")
    choose_layout(page, "focus")
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No codes").click()
        expect(menu.get_by_test_id("filter-count")).to_have_text("8 of 9 units shown")
    expect(chips(page)).to_have_text(re.compile("^no codes from Alex"))
    unit, position = page.get_by_test_id("unit"), page.get_by_test_id("position")
    expect(unit).to_have_attribute("data-unit", "r2")
    position.click()
    # A coded unit stays until one moves on, so that a second code can be added to it.
    for name in ["Typed", "Odd"]:
        code(page, name).click()
        expect(unit).to_have_attribute("data-unit", "r2")
    position.click()
    seen = []
    while len(seen) < 7:
        page.keyboard.press("ArrowRight")
        seen.append(unit.get_attribute("data-unit"))
        code(page, "Empty").click()
        expect(code(page, "Empty")).to_have_attribute(
            "aria-label", re.compile(r"^Empty \(applied\)")
        )
        position.click()
    assert seen == ["r4", "r5", "r6", "r7", "r8", "r9", "r10"]
    # The last one is still there; a fresh look finds nothing left to do.
    expect(position).to_have_text("1 of 1")
    page.get_by_role("button", name="Remove filter").click()
    expect(position).to_have_text("9 of 9")
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No codes").click()
        expect(menu.get_by_test_id("filter-count")).to_have_text("0 of 9 units shown")
    expect(page.get_by_test_id("no-units")).to_have_text("No unit matches the filters.")


def test_units_with_and_without_a_code_or_a_group_of_codes(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    start(alex, app_url)
    apply(alex, "Typed", "r3")
    apply(alex, "Odd", "r3")
    apply(alex, "Empty", "r5")
    saved(alex)
    join_as(bo, app_url, "Bo")
    apply(bo, "Typed", "r3")
    apply(bo, "Odd", "r7")

    filter_by_code(bo, "Typed", "anyone")
    expect(chips(bo)).to_have_text(re.compile('^has "Typed" from anyone'))
    assert shown_units(bo) == ["r3"]
    with filter_menu(bo) as menu:
        codes, by = menu.get_by_label("Codes"), menu.get_by_label("From")
        for choice, label, who, units in [
            ("has", "Odd", "anyone", ["r3", "r7"]),
            ("has", "Odd", "me", ["r7"]),
            ("has", "Odd", "Alex", ["r3"]),
            ("has", "Style (any of its codes)", "Alex", ["r3", "r5"]),
            (
                "lacks",
                "Style (any of its codes)",
                "anyone",
                ["r2", "r4", "r6", "r7", "r8", "r9", "r10"],
            ),
        ]:
            codes.select_option(choice)
            choose_code(menu, label)
            by.select_option(label=who)
            expect(menu.get_by_test_id("filter-count")).to_have_text(
                f"{len(units)} of 9 units shown"
            )
            assert shown_units(bo) == units, (choice, label, who)
        # Filters add up, and changing one leaves the others alone.
        codes.select_option("any")
        menu.get_by_role("button", name="Disagreement").click()
        assert shown_units(bo) == ["r3"]
        menu.get_by_role("button", name="Remove filter 1").click()
        assert shown_units(bo) == ["r3"]
        menu.get_by_role("button", name="Clear all").click()
        menu.get_by_role("button", name="No consensus").click()
        expect(menu.get_by_test_id("filter-count")).to_have_text("9 of 9 units shown")


def test_column_values_flags_and_the_rest_of_the_screen(page: Page, app_url: str) -> None:
    start(page, app_url)
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="A column value").click()
        menu.get_by_label("Column").select_option("title")
        value = menu.get_by_label("Value")
        expect(value.locator("option")).to_have_text(["add – 6", "swap – 3"])
        value.select_option(label="swap – 3")
        # The other filter's choices are those that are left.
        menu.get_by_role("button", name="A column value").click()
        menu.get_by_label("Column").last.select_option("person")
        expect(menu.get_by_label("Value").last.locator("option")).to_have_text(
            ["P2 – 1", "P10 – 2"]
        )
        menu.get_by_label("Value").last.select_option(label="P10 – 2")
        # Typing in the menu is not for the units behind it.
        page.keyboard.press("j")
    assert shown_units(page) == ["r5", "r9"]
    expect(page.get_by_role("button", name="Filter (2)")).to_be_visible()
    page.get_by_role("button", name="Agreement", exact=True).click()
    units = page.get_by_label("Units", exact=True)
    units.select_option("view")
    expect(units.locator("option:checked")).to_have_text(
        'Units where: title is "swap"; person is "P10"'
    )
    page.get_by_role("button", name="Agreement", exact=True).click()
    # Nothing of it is written down: not in the browser, not in the project.
    saved(page)
    assert "swap" not in page.evaluate("JSON.stringify(localStorage)")
    (file,) = coder_files(page)
    assert "swap" not in read_file(page, f"coders/{file}")
    reopen_as(page, "attempts", "Alex")
    expect(chips(page)).to_have_count(0)
    expect(page.get_by_test_id("unit")).to_have_count(9)

    page.locator("[data-testid=unit][data-unit=r8]").click(position={"x": 60, "y": 5})
    page.keyboard.press("f")
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="Flagged").click()
    assert shown_units(page) == ["r8"]


def test_a_column_with_very_many_values_is_for_searching(page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="responses.csv", units=240)
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No consensus").click()
        menu.get_by_role("button", name="A column value").click()
        column = menu.get_by_label("Column")
        was = column.input_value()
        column.select_option("response")
        expect(menu.get_by_test_id("too-many")).to_contain_text("response has more than 100")
        expect(column).to_have_value(was)
        # With nothing left, every value can still be chosen.
        menu.get_by_role("button", name="Clear all").click()
        menu.get_by_role("button", name="No codes").click()
        menu.get_by_label("Codes").select_option("any")
        menu.get_by_role("button", name="A column value").click()
        menu.get_by_label("Column").select_option("question")
        expect(menu.get_by_label("Value").locator("option")).to_have_text(
            [f"Q{i} – 0" for i in range(1, 7)]
        )


def test_a_deleted_code_matches_nothing_and_can_be_replaced(page: Page, app_url: str) -> None:
    start(page, app_url)
    apply(page, "Odd", "r2")
    filter_by_code(page, "Odd", "me")
    node_action(page, "Odd", "Delete…")
    page.get_by_role("button", name="Delete", exact=True).click()
    # What one looks at stays until one moves on.
    assert shown_units(page) == ["r2"]
    with filter_menu(page) as menu:
        expect(menu.get_by_label("Code", exact=True).locator("option:checked")).to_have_text(
            "(no longer in the codebook)"
        )
        menu.get_by_label("Codes").select_option("lacks")
        menu.get_by_label("Codes").select_option("has")
        expect(page.get_by_test_id("no-units")).to_be_visible()
        choose_code(menu, "Typed")
        menu.get_by_label("Codes").select_option("lacks")
    expect(page.get_by_test_id("unit")).to_have_count(9)


def test_codes_in_the_data_are_shown_like_one_more_coders(page: Page, app_url: str) -> None:
    page.set_viewport_size({"width": 1500, "height": 900})
    create_project(page, app_url, fixture="suggestions.csv", units=4)
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name)
    with changed_setup(page) as editor:
        editor.get_by_label("Codes in the data").select_option("codes")
    saved(page)
    files = coder_files(page)

    # Names the codebook does not have are told, and can be added.
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("unmatched")).to_contain_text("Calm, Surprise")
    expect(page.get_by_test_id("coders")).to_contain_text("Suggested")
    page.get_by_role("button", name="Add them to the codebook").click()
    expect(page.get_by_test_id("unmatched")).to_have_count(0)
    page.get_by_role("button", name="Project info").click()

    # Next to the codebook, and to filter by. Upper and lower case are the same name.
    first = page.get_by_test_id("unit").first
    first.click(position={"x": 60, "y": 5})
    expect(page.get_by_test_id("side-column")).to_have_text(["Alex", "Suggested", "Consensus"])
    suggested = page.locator("[data-testid=side-cell][data-coder='suggested-0000']")
    expect(suggested).to_have_count(4)
    expect(suggested.get_by_role("img", name="Applied by Suggested")).to_have_count(2)
    units = shown_units(page)
    filter_by_code(page, "Joy", "Suggested")
    assert shown_units(page) == [units[0], units[3]]

    # A new name for a code keeps its suggestions.
    node_action(page, "Joy", "Edit…")
    page.get_by_label("Name", exact=True).fill("Delight")
    page.get_by_role("button", name="Save", exact=True).click()
    expect(node(page, "Delight")).to_be_visible()
    assert shown_units(page) == [units[0], units[3]]
    page.get_by_role("button", name="Remove filter").click()
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No codes").click()
        menu.get_by_label("From").select_option(label="Suggested")
    assert shown_units(page) == [units[2]]

    # On the home screen it is one of the coders. It has no file, so one cannot be it.
    saved(page)
    assert coder_files(page) == files
    page.get_by_role("button", name="Close project").click()
    coders = page.get_by_role("list", name="Coders of suggestions").get_by_role("listitem")
    expect(coders).to_contain_text(["Alex", "Suggested"])
    expect(page.get_by_test_id("progress")).to_contain_text("3 of 4 units")
    page.get_by_role("button", name="Open suggestions").click()
    expect(page.get_by_label("Alex")).to_be_visible()
    expect(page.get_by_label("Suggested")).to_have_count(0)
