"""Several codebooks in one project (SPEC §5.7): a copy, changed, coded with, reviewed where
codes went away, locked, compared and merged."""

from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    attribute,
    code,
    coder_file,
    create_project,
    join_as,
    node,
    node_action,
    saved,
    shown_units,
    switch_to,
)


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
    unit = attribute(page.get_by_test_id("unit").first, "data-unit")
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


def test_a_codebook_is_deleted_and_restored(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    codebooks(page)
    for name in ["Second round", "Third round"]:
        new_codebook(page, name, "Codebook", use=False)
    row(page, "Second round").get_by_role("button", name="Code with this").click()
    # Neither the first one nor one's own can be deleted, nor a locked one.
    delete = "Delete…"
    for name in ["Codebook", "Second round"]:
        expect(row(page, name).get_by_role("button", name=delete)).to_have_count(0)
    third = row(page, "Third round")
    third.get_by_role("button", name="Lock").click()
    expect(third.get_by_role("button", name=delete)).to_be_disabled()
    third.get_by_role("button", name="Unlock").click()

    third.get_by_role("button", name=delete).click()
    page.get_by_role("dialog").get_by_role("button", name="Delete").click()
    expect(page.get_by_test_id("codebooks-status")).to_have_text('Deleted "Third round".')
    expect(third).to_have_count(0)
    # It is offered nowhere: neither to compare or merge with, nor to start from.
    expect(page.get_by_label("From", exact=True).locator("option")).to_have_count(2)
    page.get_by_role("button", name="New codebook…").click()
    start_from = page.get_by_role("dialog").get_by_label("Start from")
    expect(start_from.locator("option")).to_have_count(3)
    page.keyboard.press("Escape")

    # Bo codes with one that Alex deletes meanwhile, and is told.
    join_as(page, "Bo")
    codebooks(page)
    row(page, "Second round").get_by_role("button", name="Code with this").click()
    switch_to(page, "Alex")
    codebooks(page)
    row(page, "Codebook").get_by_role("button", name="Code with this").click()
    row(page, "Second round").get_by_role("button", name=delete).click()
    expect(page.get_by_role("dialog")).to_contain_text("Bo codes with it and can go on.")
    page.get_by_role("dialog").get_by_role("button", name="Delete").click()
    expect(page.get_by_test_id("deleted-codebook")).to_have_count(2)
    switch_to(page, "Bo")
    notice = page.get_by_test_id("own-codebook-deleted")
    expect(notice).to_contain_text("Alex deleted this codebook")
    page.get_by_test_id("unit").first.click(position={"x": 60, "y": 5})
    code(page, "Joy").click()
    expect(node(page, "Joy").get_by_test_id("count")).to_have_text("1")
    notice.get_by_role("button", name="Restore it").click()
    expect(notice).to_have_count(0)

    codebooks(page)
    page.get_by_role("button", name="Restore Third round").click()
    expect(page.get_by_test_id("deleted-codebook")).to_have_count(0)
    expect(row(page, "Third round")).to_contain_text("Nobody")
    # The keyboard goes on from the list.
    page.keyboard.press("Tab")
    expect(page.get_by_role("button", name="New codebook…")).to_be_focused()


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


def test_keys_that_code_are_for_ones_own_codebook(page: Page, app_url: str) -> None:
    me = create_project(page, app_url)
    add_node(page, "code", "Joy")
    codebooks(page)
    new_codebook(page, "Second", "Codebook", use=False)
    edit(page, "Second")
    go_to(page, "r2")
    for key in ["c", "0", "s"]:
        page.keyboard.press(key)
    expect(page.get_by_role("dialog")).to_have_count(0)
    # The others still work.
    page.keyboard.press("n")
    expect(page.get_by_role("dialog").get_by_label("Write a comment")).to_be_focused()
    page.keyboard.press("Escape")
    saved(page)
    assert "codes" not in coder_file(page, me).get("units", {}).get("r2", {})
    page.get_by_role("button", name="Back to your codebook").click()
    go_to(page, "r2")
    page.keyboard.press("c")
    expect(page.get_by_label("Find a code")).to_be_focused()


def test_codebooks_are_renamed_copied_and_compared(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    codebooks(page)
    dialog = page.get_by_role("dialog")
    status = page.get_by_test_id("codebooks-status")
    # As long as a name can be: a copy is called as much of it as fits.
    long = "Codes " * 33
    row(page, "Codebook").get_by_role("button", name="Rename…").click()
    dialog.get_by_label("Name").fill(long)
    dialog.get_by_role("button", name="Rename").click()
    expect(dialog).to_have_count(0)
    expect(status).to_contain_text("Renamed")
    first = page.get_by_test_id("codebook").first
    first.get_by_role("button", name="Copy…").click()
    expect(dialog.get_by_label("Name")).to_have_value(f"Copy of {long}"[:200])
    dialog.get_by_label("Code with it from now on").uncheck()
    dialog.get_by_role("button", name="Make it").click()
    expect(dialog).to_have_count(0)
    expect(page.get_by_test_id("codebook")).to_have_count(2)

    # What cannot be is said where one can put it right.
    last = page.get_by_test_id("codebook").last
    last.get_by_role("button", name="Rename…").click()
    dialog.get_by_label("Name").evaluate(
        """(field) => {
          field.value = "bell \\u0007";
          field.dispatchEvent(new InputEvent("input", { bubbles: true }));
        }"""
    )
    dialog.get_by_role("button", name="Rename").click()
    expect(dialog.get_by_test_id("refusal")).to_contain_text("control characters")
    dialog.get_by_label("Name").fill("Second")
    dialog.get_by_role("button", name="Rename").click()
    expect(dialog).to_have_count(0)

    expect(page.get_by_test_id("no-changes")).to_be_visible()
    page.get_by_label("From", exact=True).select_option(label="Second")
    page.get_by_label("to", exact=True).select_option(label="Second")
    expect(page.get_by_text("Choose two different codebooks.")).to_be_visible()
    page.get_by_label("From", exact=True).select_option(index=0)
    expect(page.get_by_test_id("no-changes")).to_be_visible()
