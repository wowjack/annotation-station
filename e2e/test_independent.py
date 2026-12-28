"""Units that are coded independently (SPEC §4.11): what the screens say of others' work, before
and after one has coded a unit. That nothing else tells more is tested in the core
(crates/core/tests/suite/independent.rs, properties.rs)."""

import re

from playwright.sync_api import Locator, Page, expect

from helpers import (
    apply,
    bring_in,
    choose_layout,
    code,
    filter_by_code,
    filter_menu,
    finish_merge,
    introduce,
    node,
    open_export,
    open_fixture,
    project_file,
    take_up,
    texts,
    zipped_fixture,
)
from test_compare import compare, consensus, count, row, rows
from test_merge import (
    agree,
    item,
    listed,
    others,
    results,
    screen,
    shown,
    team,  # noqa: F401
)


def independently(page: Page, on: bool = True) -> None:
    """Turns the setting on or off."""
    screen(page, "Project info")
    page.get_by_label("Units are coded independently").set_checked(on)
    screen(page, "Project info")


def comment(page: Page, unit: str, text: str) -> None:
    """Writes a comment on a unit of the table."""
    page.locator(f"[data-testid=unit][data-unit='{unit}']").click(position={"x": 60, "y": 5})
    page.keyboard.press("n")
    page.keyboard.type(text)
    page.get_by_role("dialog").get_by_role("button", name="Comment", exact=True).click()
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)


def unlisted(page: Page) -> Locator:
    return page.get_by_test_id("not-listed")


def test_others_work_is_shown_once_one_has_coded_the_unit(page: Page, app_url: str) -> None:
    bring_in(page, app_url, zipped_fixture())
    introduce(page, "Cy")
    choose_layout(page, "table")
    expect(others(page, "r2")).to_contain_text("Ana:")
    expect(page.get_by_test_id("side-by-side")).to_be_visible()

    independently(page)
    # Of the others' work, only how much there is.
    expect(others(page, "r2")).to_have_text("2 codings")
    expect(others(page, "r4")).to_have_text("2 codings, 1 comment")
    expect(others(page, "r6")).to_have_text("")
    expect(page.get_by_role("columnheader", name="Consensus")).to_have_count(0)
    expect(page.get_by_role("button", name="Side by side")).to_have_count(0)
    expect(page.get_by_test_id("side-by-side")).to_have_count(0)
    filter_by_code(page, "Joy", "anyone")
    expect(page.get_by_test_id("no-units")).to_be_visible()
    with filter_menu(page) as menu:
        expect(menu.get_by_test_id("independently")).to_contain_text("only looked for in units")
        menu.get_by_role("button", name="Clear all").click()
    compare(page)
    expect(page.get_by_test_id("no-rows")).to_have_text("You have not coded any of these units.")
    expect(unlisted(page)).to_contain_text("7 units are not listed")
    screen(page, "Compare")

    # One of several codes is not enough to see what they said right beside it.
    apply(page, "Frustration", "r4")
    expect(others(page, "r4")).to_contain_text("2 codings, 1 comment")
    expect(node(page, "=1+1").get_by_test_id("apply-code")).to_have_accessible_name("=1+1")
    choose_layout(page, "list")
    said = page.get_by_test_id("withheld")
    expect(said.first).to_have_text(
        "By others: 2 codings. You can compare once you have coded this unit."
    )
    expect(page.get_by_text("not exported")).to_have_count(0)
    page.get_by_role("button", name="Compare unit r4").click()
    expect(page.get_by_role("heading", name="Compare")).to_be_focused()
    count(page, "1 of 1 unit")
    expect(page.get_by_label("Units", exact=True)).to_have_value("current")
    chips = row(page, "r4").get_by_test_id("coding").get_by_test_id("chip")
    assert texts(chips) == ["=1+1", "=1+1", "(unknown code)", "Frustration"]

    # So are the comments, which one can answer there.
    page.get_by_role("button", name="1 comment on unit r4").click()
    dialog = page.get_by_role("dialog", name="Comments and flag")
    expect(dialog.get_by_test_id("comment-text")).to_have_text("not exported")
    dialog.get_by_role("button", name="Reply").click()
    page.get_by_label("Reply to Ana").fill("Why not?")
    dialog.get_by_test_id("replies").get_by_role("button", name="Reply", exact=True).click()
    expect(dialog.get_by_test_id("comment-text")).to_have_text(["not exported", "Why not?"])
    dialog.get_by_role("button", name="Flag").click()
    page.keyboard.press("Escape")
    expect(row(page, "r4").get_by_test_id("discussion")).to_contain_text("2 comments")
    expect(row(page, "r4").get_by_test_id("discussion")).to_contain_text("Flagged by Cy")
    compare(page, units="all")
    count(page, "1 of 7 units")
    expect(unlisted(page)).to_contain_text("6 units are not listed")
    compare(page, show="disagreements")
    assert rows(page) == ["r4"]
    screen(page, "Compare")
    expect(page.get_by_test_id("comment-text")).to_have_text("Why not?")

    # Without the setting, all of it is where it was.
    independently(page, on=False)
    choose_layout(page, "table")
    expect(others(page, "r2")).to_contain_text("Ana:")
    expect(said).to_have_count(0)
    expect(page.get_by_test_id("side-by-side")).to_be_visible()
    compare(page)
    count(page, "7 of 7 units")
    expect(unlisted(page)).to_have_count(0)


def test_a_merge_does_not_tell_either(team: tuple[Page, Page]) -> None:  # noqa: F811
    ana, bo = team
    independently(ana)
    take_up(bo, project_file(ana))
    assert listed(bo) == [("independent", "in")]
    expect(item(bo, "Independent coding")).to_contain_text("turned on")
    finish_merge(bo, "1 change came in.")
    screen(bo, "Merge")
    apply(bo, "Joy", "r6")
    comment(bo, "r6", "So happy")
    agree(bo, "r6", "Bo")

    take_up(ana, project_file(bo))
    assert listed(ana) == [("coding", "in"), ("consensus", "in"), ("comment", "in")]
    for what in ["Codes and flag: new", "Consensus: new", "Comment: new"]:
        expect(shown(ana)).to_contain_text(what)
        expect(shown(ana)).to_contain_text("Withheld until you have coded the unit")
        expect(ana.get_by_test_id("merge-withheld")).to_be_visible()
        ana.keyboard.press("ArrowDown")
    expect(ana.get_by_test_id("merge-item")).to_have_text([re.compile("new, withheld")] * 3)
    viewer = ana.get_by_role("main")
    for told in ["Joy", "So happy"]:
        expect(viewer.get_by_text(told)).to_have_count(0)
    shown(ana).get_by_label("Leave out").check()
    finish_merge(ana, "2 changes came in, and 1 was left out.")
    screen(ana, "Merge")
    expect(others(ana, "r6")).to_have_text("1 coding")
    screen(ana, "Project info")
    out = ana.get_by_test_id("left-out-item")
    expect(out).to_contain_text("withheld until you have coded the unit")
    screen(ana, "Project info")

    # Once Ana has coded it, all of it can be seen.
    apply(ana, "Frustration", "r6")
    ana.get_by_role("button", name="Compare unit r6").click()
    assert consensus(ana, "r6") == ["Joy"]
    expect(row(ana, "r6")).to_contain_text("Differs")
    screen(ana, "Project info")
    expect(out).to_contain_text("So happy")
    out.get_by_role("button", name='Bring back "So happy"').click()
    screen(ana, "Project info")
    expect(others(ana, "r6")).to_contain_text("1 coding, 1 comment")


def test_figures_and_exports_are_the_same_either_way(page: Page, app_url: str) -> None:
    open_fixture(page, app_url, "Bo")
    expect(code(page, "Joy")).to_be_visible()
    before = results(page)
    screen(page, "Agreement")
    main = page.get_by_role("main")
    expect(main).to_contain_text("not necessarily made independently")
    screen(page, "Agreement")
    independently(page)
    assert results(page) == before
    screen(page, "Agreement")
    expect(main).to_contain_text("Units are coded independently since")
    dialog = open_export(page)
    expect(dialog.get_by_test_id("everybodys")).to_contain_text("everybody's codes")
