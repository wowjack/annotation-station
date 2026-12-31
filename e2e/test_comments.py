"""Comments on a unit, under each reviewer's name, with replies one level deep, and the flag
between Previous and Next (SPEC §4.2)."""

from playwright.sync_api import Page, expect

from helpers import (
    coder_called,
    coder_file,
    create_project,
    join_as,
    saved,
    switch_to,
)


def test_reviewers_comment_reply_edit_and_delete(page: Page, app_url: str) -> None:
    alex = create_project(page, app_url, "Alex", layout="focus")
    unit = page.get_by_test_id("unit")
    expect(unit).to_have_attribute("data-unit", "r2")
    # The flag sits at the top, between Previous and Next.
    steps = page.get_by_test_id("unit-steps").get_by_role("button")
    expect(steps).to_have_text(["Previous", "Flag", "Leave out…", "Next"])

    # A comment is posted under the reviewer's name.
    box = page.get_by_label("Write a comment", exact=True)
    post = page.get_by_role("button", name="Comment", exact=True)
    authors = page.get_by_test_id("comment-author")
    texts = page.get_by_test_id("comment-text")
    expect(post).to_be_disabled()
    box.fill("Is this joy?")
    post.click()
    expect(box).to_have_value("")
    expect(authors).to_have_text(["Alex"])
    expect(texts).to_have_text(["Is this joy?"])
    # What is being written stays while other units are looked at.
    box.fill("Half written")
    page.get_by_role("button", name="Next", exact=True).click()
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(box).to_have_value("")
    expect(page.get_by_test_id("comment")).to_have_count(0)
    page.get_by_role("button", name="Previous", exact=True).click()
    expect(box).to_have_value("Half written")
    box.fill("")

    # Bo answers it; a reply to the reply joins the same thread.
    join_as(page, "Bo")
    expect(unit).to_have_attribute("data-unit", "r2")
    first = page.get_by_test_id("comment").first
    expect(first.get_by_test_id("comment-author")).to_have_text("Alex")
    # Only its author edits or deletes a comment.
    expect(first.get_by_role("button", name="Edit")).to_have_count(0)
    expect(first.get_by_role("button", name="Delete")).to_have_count(0)
    first.get_by_role("button", name="Reply").click()
    reply = page.get_by_label("Reply to Alex", exact=True)
    expect(reply).to_be_focused()
    reply.fill("I think so.")
    page.get_by_role("button", name="Reply", exact=True).last.click()
    replies = page.get_by_test_id("replies").get_by_test_id("comment")
    expect(replies).to_have_count(1)
    replies.first.get_by_role("button", name="Reply").click()
    reply.fill("Or [[Joy]]?")
    reply.press("Control+Enter")
    expect(replies).to_have_count(2)
    expect(page.get_by_test_id("comment-thread")).to_have_count(1)

    # Bo fixes their reply.
    replies.last.get_by_role("button", name="Edit").click()
    edit = page.get_by_label("Edit comment", exact=True)
    expect(edit).to_have_value("Or [[Joy]]?")
    edit.fill("Or not?")
    page.get_by_role("button", name="Save", exact=True).click()
    expect(replies.last.get_by_test_id("comment-text")).to_have_text("Or not?")
    expect(replies.last).to_contain_text("(edited)")

    # Alex sees the thread, and deletes their own comment: its replies stay.
    switch_to(page, "Alex")
    expect(authors).to_have_text(["Alex", "Bo", "Bo"])
    first.get_by_role("button", name="Delete").click()
    page.get_by_role("group", name="Delete this comment?").get_by_role(
        "button", name="Delete"
    ).click()
    expect(first).to_contain_text("Deleted comment")
    expect(first.get_by_role("button")).to_have_count(0)
    expect(texts).to_have_text(["I think so.", "Or not?"])
    saved(page)
    assert coder_called(page, "Alex") == alex
    (comment,) = coder_file(page, alex)["units"]["r2"]["comments"].values()
    assert comment["v"]["deleted"] is True
    assert comment["v"]["text"] == ""
    switch_to(page, "Bo")
    expect(first).to_contain_text("Deleted comment")


def test_a_unit_of_the_table_is_commented_on_and_flagged(page: Page, app_url: str) -> None:
    alex = create_project(page, app_url, "Alex")
    row = page.locator("[data-testid=unit][data-unit=r3]")
    # Nobody has said anything about it yet, and there is a button all the same.
    row.get_by_role("button", name="Comment or flag on unit r3").click()
    dialog = page.get_by_role("dialog")
    dialog.get_by_label("Write a comment").fill("Is this a loop?")
    dialog.get_by_role("button", name="Comment", exact=True).click()
    expect(dialog.get_by_test_id("comment-text")).to_have_text("Is this a loop?")
    dialog.get_by_role("button", name="Flag").click()
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    expect(row.get_by_role("button", name="1 comment")).to_be_visible()
    saved(page)
    regs = coder_file(page, alex)["units"]["r3"]
    assert regs["flag"]["v"] is True
    assert len(regs["comments"]) == 1


def test_escape_leaves_the_comment_and_not_the_search(page: Page, app_url: str) -> None:
    create_project(page, app_url, layout="focus")
    page.get_by_label("Search", exact=True).fill("loop")
    count = page.get_by_test_id("match-count")
    expect(count).to_be_visible()
    found = count.inner_text()
    box = page.get_by_label("Write a comment", exact=True)
    box.fill("Half written")
    box.press("Escape")
    expect(box).not_to_be_focused()
    expect(count).to_have_text(found)
    expect(page.get_by_label("Search", exact=True)).to_have_value("loop")
    expect(box).to_have_value("Half written")
