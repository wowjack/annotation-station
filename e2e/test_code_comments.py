"""Comments on codes and groups (SPEC §5.8): beside the units, wherever the code is, and with
whoever the project goes to. The threads themselves are those of units (test_comments.py)."""

from collections.abc import Callable

from playwright.sync_api import Locator, Page, expect

from helpers import (
    add_node,
    apply,
    choose_layout,
    create_project,
    delete,
    edit,
    finish_merge,
    join_as,
    node,
    node_action,
    open_fixture,
    project_file,
    screen,
    switch_to,
    take_up,
    texts,
)
from merge_screen import counts, item, listed, show, shown


def discussion(page: Page) -> Locator:
    """The comments on a code or group, below the codebook."""
    return page.get_by_test_id("code-comments")


def said(page: Page) -> list[str]:
    return texts(discussion(page).get_by_test_id("comment-text"))


def box(page: Page) -> Locator:
    return discussion(page).get_by_label("Write a comment", exact=True)


def say(page: Page, text: str) -> None:
    box(page).fill(text)
    box(page).press("Control+Enter")
    expect(box(page)).to_have_value("")
    expect(discussion(page).get_by_test_id("comment-text").last).to_have_text(text)


def number(page: Page, name: str, n: int) -> Locator:
    """The button that opens the comments on a code, on its row or in the list of deleted ones."""
    return page.get_by_role("button", name=f"{n} comment{'' if n == 1 else 's'} on {name}")


def test_a_code_is_discussed_beside_the_units(page: Page, app_url: str) -> None:
    create_project(page, app_url, "Ana")
    add_node(page, "group", "Affect")
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name, inside="Affect")
    page.get_by_test_id("unit").first.click(position={"x": 60, "y": 5})

    # By keyboard: from the menu to the box, and back to the code when done.
    node_action(page, "Joy", "Comments…")
    expect(box(page)).to_be_focused()
    page.keyboard.type("Is relief joy?")
    page.keyboard.press("Control+Enter")
    assert said(page) == ["Is relief joy?"]
    expect(number(page, "Joy", 1)).to_be_visible()
    # One goes on coding while they are open. What is being written stays with its code.
    box(page).fill("Half written")
    page.keyboard.press("Escape")
    page.keyboard.press("ArrowDown")
    expect(page.get_by_test_id("here")).to_have_text("r3")
    node_action(page, "Fear", "Comments…")
    expect(discussion(page).get_by_role("heading")).to_have_text("Comments on Fear")
    expect(box(page)).to_have_value("")
    number(page, "Joy", 1).click()
    expect(box(page)).to_have_value("Half written")
    box(page).fill("")
    discussion(page).get_by_role("button", name="Close the comments").click()
    expect(discussion(page)).to_have_count(0)
    expect(number(page, "Joy", 1)).to_be_focused()

    join_as(page, "Bo")
    number(page, "Joy", 1).click()
    first = discussion(page).get_by_test_id("comment").first
    expect(first.get_by_test_id("comment-author")).to_have_text("Ana")
    expect(first.get_by_role("button", name="Edit")).to_have_count(0)
    first.get_by_role("button", name="Reply").click()
    page.get_by_label("Reply to Ana", exact=True).fill("I say it is.")
    page.keyboard.press("Control+Enter")
    expect(number(page, "Joy", 2)).to_be_visible()
    # A group is discussed in the same way.
    node_action(page, "Affect", "Comments…")
    say(page, "Do we need more of these?")
    expect(number(page, "Affect", 1)).to_be_visible()


def test_comments_stay_with_a_code_whatever_becomes_of_it(page: Page, app_url: str) -> None:
    create_project(page, app_url, "Ana")
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name)
        node_action(page, name, "Comments…")
        say(page, f"About {name.lower()}.")

    # Merged into another one: with that one, and by itself in the list.
    node_action(page, "Fear", "Merge into…")
    page.get_by_label("Merge into").select_option(label="Joy")
    page.get_by_role("dialog").get_by_role("button", name="Merge").click()
    expect(node(page, "Fear")).to_have_count(0)
    # It was open, and still is.
    expect(discussion(page).get_by_role("heading")).to_have_text("Comments on Fear")
    number(page, "Joy", 2).click()
    assert said(page) == ["About joy.", "About fear."]
    expect(discussion(page).get_by_test_id("comment-about")).to_have_text(['about "Fear"'])
    page.get_by_test_id("trash").locator("summary").click()
    number(page, "Fear", 1).click()
    say(page, "They are not the same.")
    page.get_by_test_id("trash").get_by_role("button", name="Unmerge").click()
    expect(number(page, "Fear", 2)).to_be_visible()
    expect(number(page, "Joy", 1)).to_be_visible()

    # Deleted, where one can say why.
    delete(page, "Fear")
    page.get_by_test_id("trash").locator("summary").click()
    number(page, "Fear", 2).click()
    say(page, "Nobody was afraid.")
    page.get_by_test_id("trash").get_by_role("button", name="Restore").click()
    expect(node(page, "Fear")).to_be_visible()
    expect(number(page, "Fear", 3)).to_be_visible()

    # In a codebook made from this one, and one that is locked: there is nothing else to do there.
    screen(page, "Codebooks")
    page.get_by_role("button", name="New codebook…").click()
    page.get_by_role("dialog").get_by_label("Name").fill("Final")
    page.get_by_role("button", name="Make it").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    final = page.get_by_test_id("codebook").filter(has_text="Final")
    final.get_by_role("button", name="Lock").click()
    expect(final).to_contain_text("Locked")
    screen(page, "Codebooks")
    expect(page.get_by_test_id("codebook-name")).to_have_text("Final")
    page.get_by_role("button", name="Actions for Joy").click()
    choices = page.locator("[role=menu][data-state=open]").get_by_role("menuitem")
    expect(choices).to_have_text(["Comments…"])
    choices.click()
    expect(box(page)).to_be_focused()
    say(page, "As in the paper.")
    expect(number(page, "Joy", 2)).to_be_visible()
    # A codebook without it has no comments on it.
    screen(page, "Codebooks")
    page.get_by_role("button", name="New codebook…").click()
    page.get_by_role("dialog").get_by_label("Name").fill("Fresh")
    page.get_by_role("dialog").get_by_label("Start from").select_option(index=0)
    page.get_by_role("button", name="Make it").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    screen(page, "Codebooks")
    expect(page.get_by_test_id("codebook-name")).to_have_text("Fresh")
    expect(discussion(page)).to_have_count(0)


def test_what_is_said_about_a_code_reaches_the_others(
    page: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    ana, bo = page, new_browser()
    for browser, name in [(ana, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
    edit(bo, "Joy", "Description", "Also relief")
    node_action(bo, "Joy", "Comments…")
    say(bo, "They laughed when it was over.")
    node_action(bo, "Frustration", "Comments…")
    say(bo, "Too broad?")

    # It stands beside the change that it is about, and a note there becomes an answer.
    take_up(ana, project_file(bo))
    assert listed(ana) == [("new_node", "in"), ("comment", "in"), ("comment", "in")]
    item(ana, "Joy").first.click()
    expect(shown(ana).get_by_test_id("merge-comments")).to_contain_text("Bo")
    expect(shown(ana).get_by_test_id("merge-comments")).to_contain_text("They laughed")
    shown(ana).get_by_label("Leave out").check()
    shown(ana).get_by_label("A note for Bo").fill("Relief should be its own code.")
    show(ana, "Comments")
    item(ana, "Too broad?").click()
    shown(ana).get_by_label("Leave out").check()
    expect(shown(ana).get_by_test_id("merge-comments")).to_have_count(0)
    counts(ana, "1 to take in · 2 left out")
    finish_merge(ana, "1 change came in, and 2 were left out.")
    screen(ana, "Merge")
    number(ana, "Joy", 2).click()
    assert said(ana) == ["They laughed when it was over.", "Relief should be its own code."]
    expect(number(ana, "Frustration", 1)).to_have_count(0)
    screen(ana, "Project info")
    out = ana.get_by_test_id("left-out-item")
    expect(out).to_contain_text("Frustration")
    expect(out).to_contain_text("Too broad?")
    out.get_by_role("button", name='Bring back "Too broad?"').click()
    screen(ana, "Project info")
    expect(number(ana, "Frustration", 1)).to_be_visible()

    take_up(bo, project_file(ana))
    finish_merge(bo, "came in")
    screen(bo, "Merge")
    number(bo, "Joy", 2).click()
    assert said(bo) == said(ana)
    expect(number(bo, "Frustration", 1)).to_be_visible()


def test_a_code_named_in_a_comment_is_shown_as_one(page: Page, app_url: str) -> None:
    create_project(page, app_url, "Ana")
    for name in ["Joy", "Relief"]:
        add_node(page, "code", name)
    apply(page, "Joy", "r2")
    node_action(page, "Joy", "Comments…")
    box(page).fill("Not [[Relief]].")
    expect(discussion(page).get_by_test_id("comment-preview")).to_have_text("Not Relief.")
    box(page).press("Control+Enter")
    expect(discussion(page).get_by_test_id("code-reference")).to_have_text(["Relief"])
    # Nothing of it goes to the units, nor to who codes.
    expect(page.get_by_test_id("unit").first).not_to_contain_text("comment")
    join_as(page, "Bo")
    expect(page.get_by_test_id("coded")).to_have_text("0 coded")
    expect(page.get_by_test_id("unit").first).not_to_contain_text("comment")
    expect(number(page, "Joy", 1)).to_be_visible()  # but it is there for everybody
    switch_to(page, "Ana")
    expect(page.get_by_test_id("coded")).to_have_text("1 coded")
    expect(number(page, "Joy", 1)).to_be_visible()
