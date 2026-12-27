"""The filters and layout a project says everybody starts with (SPEC §6.1), and the flag
(SPEC §4.2)."""

import re

from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    changed_setup,
    code,
    coder_called,
    coder_file,
    create_project,
    filter_menu,
    join_as,
    reopen_as,
    saved,
    switch_to,
)


def apply(page: Page, name: str, *units: str) -> None:
    """Codes units through the table's checkboxes."""
    for u in units:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    code(page, name).click()
    page.get_by_role("button", name="Clear selection").click()


def start_with_the_disagreements(page: Page) -> None:
    """Makes everybody start one unit at a time, with the disagreements."""
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="Disagreement").click()
    with changed_setup(page) as editor:
        editor.locator("#setup-layout").select_option("focus")
        editor.get_by_role("button", name="Use the filters I have now").click()
        expect(editor.get_by_test_id("starting-filters")).to_contain_text("coders disagree")


def test_everybody_starts_one_at_a_time_with_the_disagreements(page: Page, app_url: str) -> None:
    # Alex and Bo agree on r2 and differ on r3 and r4.
    create_project(page, app_url, "Alex")
    add_node(page, "code", "Joy")
    add_node(page, "code", "Fear")
    apply(page, "Joy", "r2", "r3", "r4")
    join_as(page, "Bo")
    apply(page, "Joy", "r2")
    apply(page, "Fear", "r3", "r4")
    switch_to(page, "Alex")
    page.locator("[data-testid=unit][data-unit=r4]").click(position={"x": 60, "y": 5})
    start_with_the_disagreements(page)
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("setup")).to_contain_text(
        "Everybody starts with: one at a time, units where: coders disagree"
    )
    page.get_by_role("button", name="Project info").click()

    # Whoever opens it next has nothing to change before starting. There is no Consensus to
    # choose: the consensus is made in Compare.
    page.get_by_role("button", name="Switch coder").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(page.get_by_label("Consensus", exact=True)).to_have_count(0)
    page.get_by_role("button", name="Cancel").click()
    page.get_by_role("button", name="Open reflections").click()
    page.get_by_label("I'm new to this project").check()
    page.get_by_label("Your name").fill("Cy")
    page.get_by_role("button", name="Continue").click()
    unit = page.get_by_test_id("unit")
    expect(unit).to_have_count(1)
    # This browser remembers the last place in the project, Alex's at r4, among the units shown.
    expect(unit).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("2 of 2")
    page.keyboard.press("ArrowLeft")
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(page.get_by_test_id("position")).to_have_text("1 of 2")
    # The codes are in the codebook, not again under the text.
    expect(page.get_by_test_id("my-codes")).to_have_count(0)
    expect(page.get_by_test_id("other-codes")).to_have_count(0)
    # The filter can be taken off like any other.
    page.get_by_role("button", name=re.compile("^Remove filter")).click()
    expect(page.get_by_test_id("position")).to_have_text(re.compile(r" of 3$"))
    page.keyboard.press("ArrowRight")

    # A flag marks the unit, for everyone to see.
    expect(unit).to_have_attribute("data-unit", "r4")
    page.keyboard.press("f")
    expect(unit.get_by_role("button", name="Flag")).to_have_attribute("aria-pressed", "true")
    saved(page)
    cy = coder_called(page, "Cy")
    assert coder_file(page, cy)["units"]["r4"]["discuss"]["v"] is True
    switch_to(page, "Alex")
    expect(unit).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("other-flags")).to_have_text("Flagged by Cy")


def test_a_change_never_takes_the_unit_away(page: Page, app_url: str) -> None:
    # Alex and Bo differ on r2, r3 and r4; the project starts with the disagreements.
    create_project(page, app_url, "Alex")
    add_node(page, "code", "Joy")
    add_node(page, "code", "Fear")
    apply(page, "Joy", "r2", "r3", "r4")
    join_as(page, "Bo")
    apply(page, "Fear", "r2", "r3", "r4")
    start_with_the_disagreements(page)
    reopen_as(page, "reflections", "Bo")
    unit, position = page.get_by_test_id("unit"), page.get_by_test_id("position")
    while position.inner_text() != "2 of 3":
        page.keyboard.press("ArrowLeft" if position.inner_text() == "3 of 3" else "ArrowRight")
    expect(unit).to_have_attribute("data-unit", "r3")

    # Bo agrees on r3: it no longer matches, and stays until Bo moves on.
    code(page, "Fear").click()
    code(page, "Joy").click()
    expect(code(page, "Joy")).to_have_attribute("aria-label", re.compile(r"^Joy \(applied\)"))
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(position).to_have_text("2 of 3")

    # Moving on lets it go.
    page.keyboard.press("ArrowRight")
    expect(unit).to_have_attribute("data-unit", "r4")
    expect(position).to_have_text("2 of 2")
