"""What is on the current unit, as the codebook shows it (SPEC §5.4, §5.6): filled rows,
descriptions, and everyone's codes side by side."""

import pytest
from playwright.sync_api import Locator, Page, ViewportSize, expect

from helpers import (
    add_node,
    attribute,
    code,
    create_project,
    join_as,
    node,
    node_action,
    reopen_as,
    saved,
    switch_to,
)

BLUE = "rgb(28, 113, 216)"  # the first palette color, of the group "Affect"
NONE = "rgba(0, 0, 0, 0)"
WIDE: ViewportSize = {"width": 1500, "height": 900}


def filled(page: Page, name: str) -> Locator:
    """The row of a code, whose background says whether it is on the unit."""
    return node(page, name).get_by_test_id("row")


def applied_by(page: Page, name: str) -> list[str]:
    """Whose column has a circle in the row of a code."""
    circles = node(page, name).get_by_test_id("side-cell").get_by_role("img")
    return [attribute(c, "aria-label").removeprefix("Applied by ") for c in circles.all()]


def go_to(page: Page, unit: str) -> None:
    page.locator(f"[data-testid=unit][data-unit='{unit}']").click(position={"x": 60, "y": 5})


def two_coders(page: Page, app_url: str) -> str:
    """Alex applied Joy and Fear to the first unit, whose id this returns; now Bo is on it, who
    has coded nothing."""
    page.set_viewport_size(WIDE)
    create_project(page, app_url)
    add_node(page, "group", "Affect")
    for name in ["Joy", "Fear", "Calm"]:
        add_node(page, "code", name, inside="Affect")
    unit = attribute(page.get_by_test_id("unit").first, "data-unit")
    go_to(page, unit)
    code(page, "Joy").click()
    code(page, "Fear").click()
    join_as(page, "Bo")
    go_to(page, unit)
    expect(node(page, "Joy").get_by_role("img")).to_have_count(1)
    return unit


def test_rows_are_filled_for_what_is_on_the_unit(page: Page, app_url: str) -> None:
    two_coders(page, app_url)
    page.get_by_role("button", name="Side by side").click()
    expect(page.get_by_test_id("side-by-side")).to_have_count(0)

    # Alex's codes are pale in the group's color and say whose they are; a click makes one mine.
    expect(filled(page, "Joy")).not_to_have_css("background-color", BLUE)
    expect(filled(page, "Joy")).not_to_have_css("background-color", NONE)
    expect(filled(page, "Calm")).to_have_css("background-color", NONE)
    pale = filled(page, "Joy").evaluate("row => getComputedStyle(row).backgroundColor")
    expect(node(page, "Joy")).to_contain_text("Alex")
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy (by Alex)")
    code(page, "Joy").click()
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy (applied) (by Alex)")
    code(page, "Calm").click()
    page.mouse.move(10, 10)
    for name, color in [("Joy", BLUE), ("Calm", BLUE), ("Fear", pale)]:
        expect(filled(page, name)).to_have_css("background-color", color)

    # They follow the current unit.
    go_to(page, attribute(page.get_by_test_id("unit").nth(1), "data-unit"))
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy")
    for name in ["Joy", "Fear"]:
        expect(filled(page, name)).to_have_css("background-color", NONE)


def test_pointing_at_a_code_shows_what_it_means(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name)
    node_action(page, "Joy", "Edit…")
    page.get_by_label("Description").fill("Says they liked it.\nNot: merely <b>relieved</b>.")
    page.get_by_role("button", name="Save", exact=True).click()
    expect(page.locator("[role=dialog]")).to_have_count(0)

    tooltip = page.get_by_role("tooltip")
    code(page, "Joy").hover()
    expect(tooltip).to_contain_text("Says they liked it.")
    expect(tooltip).to_contain_text("<b>relieved</b>")
    expect(code(page, "Joy")).to_have_attribute("aria-describedby", "code-description")
    tooltip.hover()  # it stays while the pointer is on it
    page.wait_for_timeout(300)
    expect(tooltip).to_be_visible()
    code(page, "Fear").hover()  # which has none
    expect(tooltip).to_have_count(0)

    # By keyboard, and Esc puts it away.
    page.mouse.move(10, 10)
    page.get_by_role("button", name="Nothing applies").focus()
    page.keyboard.press("Tab")
    expect(code(page, "Joy")).to_be_focused()
    expect(tooltip).to_be_visible()
    page.keyboard.press("Escape")
    expect(tooltip).to_have_count(0)


def test_everyones_codes_side_by_side(page: Page, app_url: str) -> None:
    unit = two_coders(page, app_url)
    expect(page.get_by_test_id("side-column")).to_have_text(["Bo", "Alex", "Consensus"])
    assert applied_by(page, "Joy") == ["Alex"]
    code(page, "Joy").click()
    code(page, "Calm").click()
    expect(code(page, "Calm")).to_have_attribute("aria-label", "Calm (applied)")
    assert [applied_by(page, n) for n in ["Affect", "Joy", "Fear", "Calm"]] == [
        [],
        ["Bo", "Alex"],
        ["Alex"],
        ["Bo"],
    ]
    circle = node(page, "Joy").get_by_role("img", name="Applied by Alex")
    expect(circle).to_have_css("background-color", BLUE)

    # Every circle is under its name, whatever the row is inside of.
    middle = "e => { const b = e.getBoundingClientRect(); return b.left + b.width / 2; }"
    columns = page.get_by_test_id("side-column").evaluate_all(f"els => els.map({middle})")
    for row in [node(page, "Affect"), node(page, "Joy"), page.get_by_test_id("nothing")]:
        cells = row.get_by_test_id("side-cell")
        assert cells.evaluate_all(f"els => els.map({middle})") == pytest.approx(columns, abs=1)

    # Alex sees the same from their side.
    switch_to(page, "Alex")
    go_to(page, unit)
    expect(node(page, "Calm").get_by_role("img", name="Applied by Bo")).to_be_visible()
    expect(page.get_by_test_id("side-column")).to_have_text(["Alex", "Bo", "Consensus"])
    assert applied_by(page, "Joy") == ["Alex", "Bo"]


def test_who_says_that_nothing_applies(page: Page, app_url: str) -> None:
    two_coders(page, app_url)
    other = attribute(page.get_by_test_id("unit").nth(1), "data-unit")
    go_to(page, other)
    row = page.get_by_test_id("nothing")
    expect(row.get_by_role("img")).to_have_count(0)
    page.keyboard.press("0")
    expect(row.get_by_role("img")).to_have_accessible_name("Applied by Bo")
    switch_to(page, "Alex")
    go_to(page, other)
    expect(row.get_by_role("img")).to_have_accessible_name("Applied by Bo")
    button = row.get_by_role("button")
    expect(button).to_have_attribute("aria-label", "Nothing applies (by Bo)")
    page.get_by_role("button", name="Side by side").click()
    expect(row).to_contain_text("Bo")
    code(page, "Joy").click()  # Alex differs
    expect(row).to_contain_text("Bo")
    expect(row).to_have_attribute("data-mine", "coded")


def test_side_by_side_is_for_more_than_one_coder_and_remembered(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    expect(page.get_by_role("button", name="Side by side")).to_have_count(0)
    join_as(page, "Bo")
    expect(page.get_by_test_id("side-by-side")).to_be_visible()
    code(page, "Joy").click()
    expect(node(page, "Joy").get_by_role("img", name="Applied by Bo")).to_be_visible()
    for box in page.get_by_role("checkbox", name="Select unit").all()[:2]:
        box.click()
    expect(page.get_by_test_id("side-cell").get_by_role("img")).to_have_count(0)
    page.get_by_role("button", name="Side by side").click()
    saved(page)
    reopen_as(page, "reflections", "Bo")
    expect(page.get_by_role("button", name="Side by side")).to_be_visible()
    expect(page.get_by_test_id("side-by-side")).to_have_count(0)
