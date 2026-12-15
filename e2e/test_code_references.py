"""Codes named in text as `[[name]]`, drawn as chips in their color (SPEC §4.2, §6.4), and the
buttons that step through units one at a time (SPEC §4.1)."""

import pytest
from playwright.sync_api import Page, expect

from helpers import add_node, choose_layout, code, create_project

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

STYLE = "(e, p) => getComputedStyle(e)[p]"


def unit(page: Page, unit_id: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit_id}']")


def test_text_and_comments_show_the_codes_they_name(page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="notes.csv")
    references = unit(page, "r2").get_by_test_id("code-reference")
    # Until there is such a code, the text is shown as it was typed.
    expect(unit(page, "r2")).to_contain_text("Coded [[Joy]] because")
    expect(references).to_have_count(0)

    add_node(page, "code", "Joy")
    expect(references).to_have_text(["Joy"])
    expect(unit(page, "r2")).to_contain_text("Coded Joy because they liked it, not [[Missing]].")
    expect(unit(page, "r4").get_by_test_id("code-reference")).to_have_text(["Joy", "Joy"])
    expect(unit(page, "r3").get_by_test_id("code-reference")).to_have_count(0)
    # In the color of the code, as its chip where it is applied.
    page.get_by_label("Select unit r2", exact=True).click()
    code(page, "Joy").click()
    chip = unit(page, "r2").get_by_test_id("my-codes").get_by_test_id("chip")
    expect(chip).to_have_text("Joy")
    assert references.evaluate(STYLE, "backgroundColor") == chip.evaluate(STYLE, "backgroundColor")
    page.get_by_role("button", name="Clear selection").click()

    # Search still marks the text around them.
    page.get_by_placeholder("Search (/)").fill("liked")
    expect(unit(page, "r2").locator("mark")).to_have_text(["liked", "liked"])
    expect(references).to_have_text(["Joy"])
    page.get_by_placeholder("Search (/)").fill("")

    # A comment names codes the same way: under the box while writing, and once posted.
    choose_layout(page, "focus")
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    box = page.get_by_label("Write a comment", exact=True)
    box.fill("Maybe not [[Joy]] after all")
    preview = page.get_by_test_id("comment-preview").get_by_test_id("code-reference")
    expect(preview).to_have_text("Joy")
    page.get_by_role("button", name="Comment", exact=True).click()
    expect(box).to_have_value("")
    posted = page.get_by_test_id("comment-text")
    expect(posted).to_have_text("Maybe not Joy after all")
    expect(posted.get_by_test_id("code-reference")).to_have_text("Joy")


def test_previous_and_next_step_through_the_units_one_at_a_time(page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="notes.csv", layout="focus")
    shown = page.get_by_test_id("unit")
    previous = shown.get_by_role("button", name="Previous", exact=True)
    following = shown.get_by_role("button", name="Next", exact=True)
    expect(shown).to_have_attribute("data-unit", "r2")
    expect(previous).to_be_disabled()
    following.click()
    expect(shown).to_have_attribute("data-unit", "r3")
    following.click()
    expect(shown).to_have_attribute("data-unit", "r4")
    expect(following).to_be_disabled()
    previous.click()
    expect(shown).to_have_attribute("data-unit", "r3")
    # Top left and top right of the unit.
    box = shown.bounding_box()
    assert previous.bounding_box()["x"] - box["x"] < 40
    right = following.bounding_box()
    assert box["x"] + box["width"] - (right["x"] + right["width"]) < 40
    first_field = shown.get_by_text("id", exact=True).bounding_box()
    assert right["y"] + right["height"] <= first_field["y"]
    assert previous.bounding_box()["y"] == right["y"]
