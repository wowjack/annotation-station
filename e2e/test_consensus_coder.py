"""The consensus coder (SPEC §3.2, §7.2), the filters a project starts with (SPEC §6.1), and
the flag (SPEC §4.2)."""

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
    my_codings,
    node,
    open_project,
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


def applied(page: Page, name: str) -> None:
    expect(code(page, name)).to_have_attribute("aria-label", re.compile(rf"^{name} \(applied\)"))


def test_the_consensus_coder_walks_through_the_disagreements(
    context: BrowserContext, app_url: str
) -> None:
    # Alex and Bo agree on r2 and differ on r3 and r4.
    alex, bo = context.new_page(), context.new_page()
    a = create_project(alex, app_url, "Alex")
    add_node(alex, "code", "Joy")
    add_node(alex, "code", "Fear")
    apply(alex, "Joy", "r2", "r3", "r4")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Fear")).to_be_visible(timeout=CYCLE_MS)
    apply(bo, "Joy", "r2")
    apply(bo, "Fear", "r3", "r4")
    saved(bo)
    b = next(c.removesuffix(".json") for c in coder_files(bo) if not c.startswith(a))
    before = {coder: my_codings(alex, coder) for coder in (a, b)}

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

    # Whoever opens it as Consensus has nothing to change before starting.
    page = context.new_page()
    open_project(page, app_url)
    page.get_by_label("Consensus", exact=True).check()
    page.get_by_role("button", name="Continue").click()
    saved(page)
    expect(page.get_by_test_id("current-coder")).to_have_text("Consensus")
    unit = page.get_by_test_id("unit")
    expect(unit).to_have_count(1)
    # This browser remembers the last place in the project, Alex's at r4, among the units shown.
    expect(unit).to_have_attribute("data-unit", "r4")
    expect(page.get_by_test_id("position")).to_have_text("2 of 2")
    page.keyboard.press("ArrowLeft")
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(page.get_by_test_id("position")).to_have_text("1 of 2")
    expect(page.get_by_test_id("side-column")).to_have_text(["Consensus", "Alex", "Bo"])
    # The codes are in the codebook, not again under the text.
    expect(page.get_by_test_id("my-codes")).to_have_count(0)
    expect(page.get_by_test_id("other-codes")).to_have_count(0)

    # Applying codes sets the consensus; no coder's codes can be taken over here.
    expect(unit.get_by_role("button", name=re.compile(r"^Use "))).to_have_count(0)
    code(page, "Fear").click()
    applied(page, "Fear")
    code(page, "Joy").click()
    applied(page, "Joy")
    page.keyboard.press("ArrowRight")
    expect(unit).to_have_attribute("data-unit", "r4")
    code(page, "Fear").click()
    applied(page, "Fear")
    page.keyboard.press("f")
    expect(unit.get_by_role("button", name="Flag")).to_have_attribute("aria-pressed", "true")
    saved(page)

    # It is the consensus, in the consensus coder's file; nobody's own codes changed.
    mine = next(c.removesuffix(".json") for c in coder_files(page) if c.startswith("consensus-"))
    doc = coder_file(page, mine)
    consensus = doc["codebooks"]["b_0000000000"]["consensus"]
    assert sorted(consensus) == ["r3", "r4"]
    assert len(consensus["r3"]["v"]) == 2
    assert len(consensus["r4"]["v"]) == 1
    assert all("codes" not in regs for regs in doc["units"].values())
    assert doc["units"]["r4"]["discuss"]["v"] is True
    assert {coder: my_codings(page, coder) for coder in (a, b)} == before

    # Alex sees it, and who flagged what.
    sync_now(alex)
    expect(alex.get_by_test_id("unit")).to_have_attribute("data-unit", "r4")
    expect(alex.get_by_test_id("other-flags")).to_have_text(
        "Flagged by Consensus", timeout=CYCLE_MS
    )
    alex.keyboard.press("ArrowLeft")
    expect(alex.get_by_test_id("unit")).to_have_attribute("data-unit", "r3")
    expect(
        node(alex, "Joy").locator("[data-testid=side-cell][data-coder=consensus] [role=img]")
    ).to_be_visible()

    # The next one to choose Consensus continues in the same file.
    page.get_by_role("button", name="Close project").click()
    open_project(page, app_url)
    page.get_by_label("Consensus", exact=True).check()
    page.get_by_role("button", name="Continue").click()
    saved(page)
    assert [c for c in coder_files(page) if c.startswith("consensus-")] == [f"{mine}.json"]
