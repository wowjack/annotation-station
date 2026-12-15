"""The filters and layout a project says everybody starts with (SPEC §6.1), and the flag
(SPEC §4.2)."""

import re

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    add_node,
    changed_setup,
    code,
    coder_file,
    coder_files,
    create_project,
    filter_menu,
    join_as,
    node,
    open_project,
    reopen_as,
    sync_now,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

CYCLE_MS = 6_000  # one sync cycle and a second to redraw


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def apply(page: Page, name: str, *units: str) -> None:
    """Codes units through the table's checkboxes."""
    for u in units:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    code(page, name).click()
    page.get_by_role("button", name="Clear selection").click()


def test_everybody_starts_one_at_a_time_with_the_disagreements(
    context: BrowserContext, app_url: str
) -> None:
    # Alex and Bo agree on r2 and differ on r3 and r4.
    alex, bo = context.new_page(), context.new_page()
    create_project(alex, app_url, "Alex")
    add_node(alex, "code", "Joy")
    add_node(alex, "code", "Fear")
    apply(alex, "Joy", "r2", "r3", "r4")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Fear")).to_be_visible(timeout=CYCLE_MS)
    apply(bo, "Joy", "r2")
    apply(bo, "Fear", "r3", "r4")
    saved(bo)

    # Alex makes everybody start one at a time, with the disagreements.
    sync_now(alex)
    with filter_menu(alex) as menu:
        menu.get_by_role("button", name="Disagreement").click()
    with changed_setup(alex) as editor:
        editor.locator("#setup-layout").select_option("focus")
        editor.get_by_role("button", name="Use the filters I have now").click()
        expect(editor.get_by_test_id("starting-filters")).to_contain_text("coders disagree")
    alex.get_by_role("button", name="Project info").click()
    expect(alex.get_by_test_id("setup")).to_contain_text(
        "Everybody starts with: one at a time, units where: coders disagree"
    )
    alex.get_by_role("button", name="Project info").click()
    saved(alex)

    # Whoever opens it next has nothing to change before starting. There is no Consensus to
    # choose: the consensus is made in Compare.
    page = context.new_page()
    open_project(page, app_url)
    expect(page.get_by_label("Consensus", exact=True)).to_have_count(0)
    page.get_by_role("button", name="Cancel").click()
    join_as(page, app_url, "Cy")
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
    mine = next(c.removesuffix(".json") for c in coder_files(page) if c.startswith("cy-"))
    assert coder_file(page, mine)["units"]["r4"]["discuss"]["v"] is True
    sync_now(alex)
    expect(alex.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(alex.get_by_test_id("other-flags")).to_have_text("Flagged by Cy", timeout=CYCLE_MS)


def test_a_change_never_takes_the_unit_away(context: BrowserContext, app_url: str) -> None:
    # Alex and Bo differ on r2, r3 and r4; the project starts with the disagreements.
    alex, bo = context.new_page(), context.new_page()
    create_project(alex, app_url, "Alex")
    add_node(alex, "code", "Joy")
    add_node(alex, "code", "Fear")
    apply(alex, "Joy", "r2", "r3", "r4")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Fear")).to_be_visible(timeout=CYCLE_MS)
    apply(bo, "Fear", "r2", "r3", "r4")
    saved(bo)
    sync_now(alex)
    with filter_menu(alex) as menu:
        menu.get_by_role("button", name="Disagreement").click()
    with changed_setup(alex) as editor:
        editor.locator("#setup-layout").select_option("focus")
        editor.get_by_role("button", name="Use the filters I have now").click()
    saved(alex)
    sync_now(bo)
    saved(bo)
    reopen_as(bo, "reflections", "Bo")
    unit, position = bo.get_by_test_id("unit"), bo.get_by_test_id("position")
    while position.inner_text() != "2 of 3":
        bo.keyboard.press("ArrowLeft" if position.inner_text() == "3 of 3" else "ArrowRight")
    expect(unit).to_have_attribute("data-unit", "r3")

    # Bo agrees on r3: it no longer matches, and stays until Bo moves on.
    code(bo, "Fear").click()
    code(bo, "Joy").click()
    expect(code(bo, "Joy")).to_have_attribute("aria-label", re.compile(r"^Joy \(applied\)"))
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(position).to_have_text("2 of 3")
    saved(bo)

    # Alex agrees on r2, before it: Bo still sees r3.
    alex.get_by_role("button", name="Remove filter").click()
    alex.get_by_label("Layout", exact=True).select_option("table")
    apply(alex, "Joy", "r2")  # off: everyone ticked has it
    apply(alex, "Fear", "r2")
    saved(alex)
    sync_now(bo)
    expect(position).to_have_text("1 of 2", timeout=CYCLE_MS)
    expect(unit).to_have_attribute("data-unit", "r3")

    # Moving on lets it go.
    bo.keyboard.press("ArrowRight")
    expect(unit).to_have_attribute("data-unit", "r4")
    expect(position).to_have_text("1 of 1")
