"""Several codebooks in one project (SPEC §5.7): a copy, changed, coded with, reviewed where
codes went away, locked, compared and merged."""

import pytest
from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    code,
    coder_file,
    create_project,
    node,
    node_action,
    shown_units,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def codebooks(page: Page) -> None:
    """Opens or closes the Codebooks screen."""
    page.get_by_role("button", name="Codebooks", exact=True).click()


def go_to(page: Page, unit: str) -> None:
    page.locator(f"[data-testid=unit][data-unit='{unit}']").click(position={"x": 60, "y": 5})


def row(page: Page, name: str):
    return page.get_by_test_id("codebook").filter(has=page.get_by_text(name, exact=True))


def new_codebook(page: Page, name: str, from_: str, use: bool) -> None:
    page.get_by_role("button", name="New codebook…").click()
    dialog = page.get_by_role("dialog")
    dialog.get_by_label("Name").fill(name)
    dialog.get_by_label("Start from").select_option(label=f'A copy of "{from_}"')
    dialog.get_by_label("Code with it from now on").set_checked(use)
    dialog.get_by_role("button", name="Make it").click()
    expect(dialog).to_have_count(0)


def edit(page: Page, book: str) -> None:
    """Changes a codebook that is not the one coded with, from the Codebooks screen."""
    row(page, book).get_by_role("button", name="Edit", exact=True).click()
    expect(page.get_by_test_id("codebook-name")).to_have_text(book)
    expect(page.get_by_test_id("editing-other")).to_be_visible()


def rename_code(page: Page, old: str, new: str) -> None:
    node_action(page, old, "Edit…")
    page.get_by_label("Name", exact=True).fill(new)
    page.get_by_role("button", name="Save").click()
    expect(node(page, new)).to_be_visible()


def test_a_newer_codebook_takes_over_codings_and_asks_about_the_rest(
    page: Page, app_url: str
) -> None:
    me = create_project(page, app_url)
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name)
    unit = page.get_by_test_id("unit").first.get_attribute("data-unit")
    go_to(page, unit)
    code(page, "Joy").click()
    code(page, "Fear").click()
    saved(page)
    expect(page.get_by_test_id("codebook-name")).to_have_text("Codebook")

    # A copy, changed without coding with it yet: Fear goes away.
    codebooks(page)
    new_codebook(page, "Second round", "Codebook", use=False)
    expect(page.get_by_test_id("codebooks-status")).to_have_text('Made "Second round".')
    edit(page, "Second round")
    expect(code(page, "Joy")).to_be_disabled()
    node_action(page, "Fear", "Delete…")
    page.get_by_role("dialog").get_by_role("button", name="Delete").click()
    expect(node(page, "Fear")).to_have_count(0)
    page.get_by_role("button", name="Back to your codebook").click()
    expect(page.get_by_test_id("codebook-name")).to_have_text("Codebook")
    expect(node(page, "Fear")).to_be_visible()

    # What changed, and coding with the new one: the unit with Fear waits for review.
    codebooks(page)
    changes = page.get_by_test_id("changes")
    expect(changes).to_have_text('Deleted "Fear"')
    row(page, "Second round").get_by_role("button", name="Code with this").click()
    status = page.get_by_test_id("codebooks-status")
    expect(status).to_contain_text('You code with "Second round" now.')
    expect(status).to_contain_text("1 coding made with another codebook waits for your review")
    codebooks(page)
    expect(page.get_by_test_id("codebook-name")).to_have_text("Second round")
    expect(page.get_by_test_id("outdated-count")).to_contain_text("1 of your codings")
    page.get_by_role("button", name="Show them").click()
    assert shown_units(page) == [unit]

    go_to(page, unit)
    notice = page.get_by_test_id("outdated")
    expect(notice).to_contain_text('You coded this unit with "Codebook"')
    expect(notice).to_contain_text("Joy is there")
    expect(notice).to_contain_text("Fear is not there and will be dropped")
    notice.get_by_role("button", name='Move to "Second round"').click()
    expect(notice).to_have_count(0)
    saved(page)
    regs = coder_file(page, me)["units"][unit]
    second = coder_file(page, me)["uses"]["v"]
    assert regs["codebook"]["v"] == second
    assert len(regs["codes"]["v"]) == 1

    # The first one, locked: it is still there to look at, and cannot be changed.
    codebooks(page)
    row(page, "Codebook").get_by_role("button", name="Lock").click()
    first = row(page, "Codebook")
    expect(first).to_contain_text("Locked")
    expect(first.get_by_role("button", name="Edit", exact=True)).to_be_disabled()
    expect(first.get_by_role("button", name="Rename…")).to_be_disabled()
    first.get_by_role("button", name="Unlock").click()
    expect(first).to_contain_text("Unlocked by Alex")


def test_two_copies_merge_into_a_new_codebook(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    for name in ["Joy", "Fear", "Calm"]:
        add_node(page, "code", name)
    codebooks(page)
    new_codebook(page, "Mine", "Codebook", use=False)
    new_codebook(page, "Theirs", "Codebook", use=False)

    # Each side renames something of its own; both rename Joy, differently.
    edit(page, "Mine")
    rename_code(page, "Joy", "Happiness")
    rename_code(page, "Fear", "Worry")
    codebooks(page)
    edit(page, "Theirs")
    rename_code(page, "Joy", "Delight")
    add_node(page, "code", "Anger")
    codebooks(page)

    merge = page.get_by_role("region", name="Merge two codebooks")
    merge.get_by_label("First codebook").select_option(label="Mine")
    merge.get_by_label("Second codebook").select_option(label="Theirs")
    expect(merge.get_by_test_id("merge-summary")).to_contain_text("1 difference to choose")
    conflict = merge.get_by_test_id("conflict")
    expect(conflict).to_contain_text("Happiness / Delight")
    button = merge.get_by_role("button", name="Merge", exact=True)
    merge.get_by_label("Name of the new codebook").fill("Together")
    expect(button).to_be_disabled()
    conflict.get_by_label("Write it:").check()
    conflict.get_by_label("New name").fill("Joyfulness")
    merge.get_by_label("Code with it from now on").check()
    button.click()

    expect(page.get_by_test_id("codebooks-status")).to_contain_text('You code with "Together" now.')
    expect(row(page, "Together")).to_contain_text('Merge of "Mine" and "Theirs"')
    codebooks(page)
    expect(page.get_by_test_id("codebook-name")).to_have_text("Together")
    for name in ["Joyfulness", "Worry", "Calm", "Anger"]:
        expect(node(page, name)).to_be_visible()
    expect(node(page, "Fear")).to_have_count(0)
