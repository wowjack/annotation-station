"""What is on the current unit, as the codebook shows it (SPEC §5.4, §5.6): filled rows,
descriptions, and everyone's codes side by side."""

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    add_node,
    code,
    create_project,
    join_as,
    node,
    node_action,
    reopen_as,
    sync_now,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

BLUE = "rgb(28, 113, 216)"  # the first palette color, of the group "Affect"
WIDE = {"width": 1500, "height": 900}


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def background(page: Page, name: str) -> str:
    return (
        node(page, name)
        .get_by_test_id("row")
        .evaluate("row => getComputedStyle(row).backgroundColor")
    )


def applied_by(page: Page, name: str) -> list[str]:
    """Whose column has a circle in the row of a code."""
    circles = node(page, name).get_by_test_id("side-cell").get_by_role("img")
    return [c.get_attribute("aria-label").removeprefix("Applied by ") for c in circles.all()]


def go_to(page: Page, unit: str) -> None:
    page.locator(f"[data-testid=unit][data-unit='{unit}']").click(position={"x": 60, "y": 5})


def two_coders(context: BrowserContext, app_url: str) -> tuple[Page, Page]:
    """Alex applied Joy and Fear to r1; Bo is on r1 too and has coded nothing."""
    alex, bo = context.new_page(), context.new_page()
    for page in (alex, bo):
        page.set_viewport_size(WIDE)
    create_project(alex, app_url)
    add_node(alex, "group", "Affect")
    for name in ["Joy", "Fear", "Calm"]:
        add_node(alex, "code", name, inside="Affect")
    unit = alex.get_by_test_id("unit").first.get_attribute("data-unit")
    go_to(alex, unit)
    code(alex, "Joy").click()
    code(alex, "Fear").click()
    saved(alex)
    join_as(bo, app_url, "Bo")
    go_to(bo, unit)
    expect(node(bo, "Joy").get_by_role("img")).to_have_count(1)
    return alex, bo


def test_rows_are_filled_for_what_is_on_the_unit(context: BrowserContext, app_url: str) -> None:
    _, bo = two_coders(context, app_url)
    bo.get_by_role("button", name="Side by side").click()
    expect(bo.get_by_test_id("side-by-side")).to_have_count(0)

    # Alex's codes are pale in the group's color and say whose they are; a click makes one mine.
    pale = background(bo, "Joy")
    assert pale not in (BLUE, "rgba(0, 0, 0, 0)")
    assert background(bo, "Calm") == "rgba(0, 0, 0, 0)"
    expect(node(bo, "Joy")).to_contain_text("Alex")
    expect(code(bo, "Joy")).to_have_attribute("aria-label", "Joy (by Alex)")
    code(bo, "Joy").click()
    expect(code(bo, "Joy")).to_have_attribute("aria-label", "Joy (applied) (by Alex)")
    code(bo, "Calm").click()
    bo.mouse.move(10, 10)
    assert background(bo, "Joy") == background(bo, "Calm") == BLUE
    assert background(bo, "Fear") == pale

    # They follow the current unit.
    other = bo.get_by_test_id("unit").nth(1).get_attribute("data-unit")
    go_to(bo, other)
    expect(code(bo, "Joy")).to_have_attribute("aria-label", "Joy")
    assert background(bo, "Joy") == background(bo, "Fear") == "rgba(0, 0, 0, 0)"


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
    page.get_by_role("button", name="Codebook actions").focus()
    page.keyboard.press("Tab")
    expect(code(page, "Joy")).to_be_focused()
    expect(tooltip).to_be_visible()
    page.keyboard.press("Escape")
    expect(tooltip).to_have_count(0)


def test_everyones_codes_side_by_side(context: BrowserContext, app_url: str) -> None:
    alex, bo = two_coders(context, app_url)
    expect(bo.get_by_test_id("side-column")).to_have_text(["Bo", "Alex", "Consensus"])
    assert applied_by(bo, "Joy") == ["Alex"]
    code(bo, "Joy").click()
    code(bo, "Calm").click()
    expect(code(bo, "Calm")).to_have_attribute("aria-label", "Calm (applied)")
    assert [applied_by(bo, n) for n in ["Affect", "Joy", "Fear", "Calm"]] == [
        [],
        ["Bo", "Alex"],
        ["Alex"],
        ["Bo"],
    ]
    circle = node(bo, "Joy").get_by_role("img", name="Applied by Alex")
    assert circle.evaluate("e => getComputedStyle(e).backgroundColor") == BLUE

    # Every circle is under its name, whatever the row is inside of.
    middle = "e => { const b = e.getBoundingClientRect(); return b.left + b.width / 2; }"
    columns = bo.get_by_test_id("side-column").evaluate_all(f"els => els.map({middle})")
    for name in ["Affect", "Joy"]:
        cells = node(bo, name).get_by_test_id("side-cell")
        assert cells.evaluate_all(f"els => els.map({middle})") == pytest.approx(columns, abs=1)

    # Alex sees the same from their side.
    saved(bo)
    sync_now(alex)
    expect(node(alex, "Calm").get_by_role("img", name="Applied by Bo")).to_be_visible()
    expect(alex.get_by_test_id("side-column")).to_have_text(["Alex", "Bo", "Consensus"])
    assert applied_by(alex, "Joy") == ["Alex", "Bo"]


def test_side_by_side_is_for_more_than_one_coder_and_remembered(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    expect(page.get_by_role("button", name="Side by side")).to_have_count(0)
    saved(page)
    page.get_by_role("button", name="Close project").click()
    join_as(page, app_url, "Bo")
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
