"""Comments on a unit, under each reviewer's name, with replies one level deep, and the flag
between Previous and Next (SPEC §4.2)."""

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import coder_file, coder_files, create_project, join_as, sync_now

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

CYCLE_MS = 6_000  # one sync cycle and a second to redraw


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def arrive(page: Page) -> None:
    """Reads what the others saved."""
    sync_now(page)
    saved(page)


def test_reviewers_comment_reply_edit_and_delete(context: BrowserContext, app_url: str) -> None:
    alex, bo = context.new_page(), context.new_page()
    create_project(alex, app_url, "Alex", layout="focus")
    unit = alex.get_by_test_id("unit")
    expect(unit).to_have_attribute("data-unit", "r2")
    # The flag sits at the top, between Previous and Next.
    steps = alex.get_by_test_id("unit-steps").get_by_role("button")
    expect(steps).to_have_text(["Previous", "Flag", "Next"])

    # A comment is posted under the reviewer's name.
    box = alex.get_by_label("Write a comment", exact=True)
    post = alex.get_by_role("button", name="Comment", exact=True)
    expect(post).to_be_disabled()
    box.fill("Is this joy?")
    post.click()
    expect(box).to_have_value("")
    expect(alex.get_by_test_id("comment-author")).to_have_text(["Alex"])
    expect(alex.get_by_test_id("comment-text")).to_have_text(["Is this joy?"])
    # What is being written stays while other units are looked at.
    box.fill("Half written")
    alex.get_by_role("button", name="Next", exact=True).click()
    expect(unit).to_have_attribute("data-unit", "r3")
    expect(box).to_have_value("")
    expect(alex.get_by_test_id("comment")).to_have_count(0)
    alex.get_by_role("button", name="Previous", exact=True).click()
    expect(box).to_have_value("Half written")
    box.fill("")
    saved(alex)

    # Bo answers it; a reply to the reply joins the same thread.
    join_as(bo, app_url, "Bo")
    expect(bo.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    first = bo.get_by_test_id("comment").first
    expect(first.get_by_test_id("comment-author")).to_have_text("Alex", timeout=CYCLE_MS)
    # Only its author edits or deletes a comment.
    expect(first.get_by_role("button", name="Edit")).to_have_count(0)
    expect(first.get_by_role("button", name="Delete")).to_have_count(0)
    first.get_by_role("button", name="Reply").click()
    reply = bo.get_by_label("Reply to Alex", exact=True)
    expect(reply).to_be_focused()
    reply.fill("I think so.")
    bo.get_by_role("button", name="Reply", exact=True).last.click()
    replies = bo.get_by_test_id("replies").get_by_test_id("comment")
    expect(replies).to_have_count(1)
    replies.first.get_by_role("button", name="Reply").click()
    reply.fill("Or [[Joy]]?")
    reply.press("Control+Enter")
    expect(replies).to_have_count(2)
    expect(bo.get_by_test_id("comment-thread")).to_have_count(1)

    # Bo fixes their reply.
    replies.last.get_by_role("button", name="Edit").click()
    edit = bo.get_by_label("Edit comment", exact=True)
    expect(edit).to_have_value("Or [[Joy]]?")
    edit.fill("Or not?")
    bo.get_by_role("button", name="Save", exact=True).click()
    expect(replies.last.get_by_test_id("comment-text")).to_have_text("Or not?")
    expect(replies.last).to_contain_text("(edited)")
    saved(bo)

    # Alex sees the thread, and deletes their own comment: its replies stay.
    arrive(alex)
    authors = alex.get_by_test_id("comment-author")
    expect(authors).to_have_text(["Alex", "Bo", "Bo"], timeout=CYCLE_MS)
    root = alex.get_by_test_id("comment").first
    root.get_by_role("button", name="Delete").click()
    alex.get_by_role("group", name="Delete this comment?").get_by_role(
        "button", name="Delete"
    ).click()
    expect(root).to_contain_text("Deleted comment")
    expect(root.get_by_role("button")).to_have_count(0)
    expect(alex.get_by_test_id("comment-text")).to_have_text(["I think so.", "Or not?"])
    saved(alex)
    mine = next(c.removesuffix(".json") for c in coder_files(alex) if c.startswith("alex-"))
    (comment,) = coder_file(alex, mine)["units"]["r2"]["comments"].values()
    assert comment["v"]["deleted"] is True
    assert comment["v"]["text"] == ""
    arrive(bo)
    expect(bo.get_by_test_id("comment").first).to_contain_text("Deleted comment", timeout=CYCLE_MS)
