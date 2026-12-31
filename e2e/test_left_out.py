"""Leaving work and data out for everybody, and bringing it back (SPEC §3.7)."""

import json
import re

from playwright.sync_api import Locator, Page, expect

from helpers import (
    bring_in,
    choose_coder,
    choose_layout,
    code,
    coder_file,
    download,
    fixture_files,
    open_export,
    open_fixture,
    shown_units,
    switch_to,
    zipped,
)


def screen(page: Page, name: str) -> None:
    page.get_by_role("button", name=name, exact=True).click()


def leave_out(page: Page, button: Locator, title: str) -> None:
    """Presses a button that asks first, and says yes."""
    button.click()
    dialog = page.get_by_role("dialog", name=title)
    expect(dialog).to_contain_text("until somebody brings it back")
    dialog.get_by_role("button", name="Leave out").click()
    expect(dialog).to_have_count(0)


def entries(page: Page) -> Locator:
    """What the project info lists as left out."""
    return page.get_by_test_id("left-out")


def coder_row(page: Page, name: str) -> Locator:
    return page.get_by_test_id("coders").get_by_role("row").filter(has_text=name)


def compared(page: Page, unit: str) -> Locator:
    return page.locator(f"[data-testid=compare-row][data-unit='{unit}']")


def expect_applied(page: Page, name: str, on: bool = True) -> None:
    """Checks whether I applied a code to the current unit."""
    label = code(page, name)
    applied = re.compile(r"\(applied\)")
    if on:
        expect(label).to_have_attribute("aria-label", applied)
    else:
        expect(label).not_to_have_attribute("aria-label", applied)


def codes_csv(page: Page) -> str:
    dialog = open_export(page)
    _, content = download(page, "Download Codes")
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    return content.decode()


def test_a_unit_is_left_out_and_comes_back_as_it_was(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    choose_layout(page, "focus")
    assert shown_units(page) == ["r1"]
    expect_applied(page, "Frustration")
    before = codes_csv(page)

    button = page.get_by_test_id("unit-steps").get_by_role("button", name="Leave out…")
    button.click()
    page.get_by_role("dialog").get_by_role("button", name="Cancel").click()
    assert shown_units(page) == ["r1"]
    leave_out(page, button, "Leave out unit r1?")
    # One goes on with the unit now in its place.
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    expect(page.get_by_test_id("position")).to_contain_text("1 of 6")
    assert "r1," not in codes_csv(page)

    screen(page, "Project info")
    expect(entries(page)).to_have_count(1)
    expect(entries(page)).to_contain_text("1 unit")
    expect(entries(page)).to_contain_text("left out by Ana")
    expect(entries(page).get_by_test_id("left-out-item")).to_contain_text("I kept losing my place.")
    page.get_by_role("button", name="Bring back unit r1", exact=True).click()
    expect(page.get_by_test_id("nothing-left-out")).to_be_visible()
    screen(page, "Project info")
    choose_layout(page, "table")
    assert shown_units(page) == ["r1", "r2", "r,3", "r4", "r5", "r6", "r7"]
    assert codes_csv(page) == before


def test_selected_units_are_left_out_together(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    choose_layout(page, "table")
    for unit in ["r2", "r4"]:
        page.get_by_label(f"Select unit {unit}", exact=True).click()
    bar = page.get_by_test_id("selection-bar")
    leave_out(page, bar.get_by_role("button", name="Leave out…"), "Leave out 2 units?")
    expect(page.get_by_test_id("selected")).to_have_count(0)
    assert shown_units(page) == ["r1", "r,3", "r5", "r6", "r7"]

    screen(page, "Project info")
    expect(entries(page)).to_have_count(1)
    expect(entries(page).get_by_test_id("left-out-item")).to_have_count(2)
    back = page.get_by_role("button", name="Bring back unit r2", exact=True)
    back.focus()
    page.keyboard.press("Enter")
    expect(entries(page).get_by_test_id("left-out-item")).to_have_count(1)
    # The keyboard goes on from the list, not from the top of the page.
    page.keyboard.press("Tab")
    expect(entries(page).get_by_role("button", name="Bring back 1 unit")).to_be_focused()
    screen(page, "Project info")
    assert shown_units(page) == ["r1", "r2", "r,3", "r5", "r6", "r7"]


def test_every_unit_can_be_left_out(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    choose_layout(page, "list")
    page.get_by_role("button", name="Select all 7 shown").click()
    bar = page.get_by_test_id("selection-bar")
    leave_out(page, bar.get_by_role("button", name="Leave out…"), "Leave out 7 units?")
    expect(page.get_by_text("Every unit of this project is left out")).to_be_visible()
    for name in ["Compare", "Agreement", "Summary"]:
        screen(page, name)
        expect(page.get_by_role("heading", name=name, exact=True)).to_be_visible()
        screen(page, name)
    screen(page, "Project info")
    page.get_by_role("button", name="Bring back 7 units", exact=True).click()
    screen(page, "Project info")
    expect(page.get_by_test_id("unit")).to_have_count(7)


def test_a_coding_is_left_out_and_its_coder_finds_out(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    screen(page, "Compare")
    # The cell tells whose it is; nothing asks, since one press brings it back.
    button = compared(page, "r2").get_by_role("button", name="Leave out Bo's for unit r2")
    button.focus()
    page.keyboard.press("Enter")
    expect(button).to_have_count(0)
    expect(compared(page, "r2").locator("button:focus")).to_have_count(1)
    note = page.get_by_test_id("left-out-note")
    expect(note).to_contain_text("Left out, so not counted here: 1 unit coded by Bo.")
    note.get_by_role("button", name="Show what is left out").click()
    title = page.get_by_role("heading", name="What is left out")
    expect(title).to_be_focused()
    expect(title).to_be_in_viewport()
    screen(page, "Agreement")
    expect(note).to_contain_text("1 unit coded by Bo")
    page.get_by_role("checkbox", name="Bo").uncheck()
    expect(note).to_have_count(0)
    assert "r2,bo-0002" not in codes_csv(page)

    switch_to(page, "Bo")
    choose_layout(page, "table")
    page.locator("[data-unit=r1]").click(position={"x": 60, "y": 5})
    notice = page.get_by_test_id("own-left-out")
    expect(notice).to_have_count(0)
    page.locator("[data-unit=r2]").click(position={"x": 60, "y": 5})
    expect(notice).to_contain_text("Ana left out your codes for this unit")
    expect(notice).to_contain_text("Joy")
    expect_applied(page, "Joy", False)
    notice.get_by_role("button", name="Count it again").click()
    expect(notice).to_have_count(0)
    expect_applied(page, "Joy")
    assert "r2,bo-0002,Joy" in codes_csv(page)


def test_coding_a_left_out_unit_again_starts_from_nothing(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    screen(page, "Compare")
    compared(page, "r1").get_by_role("button", name="Leave out Bo's for unit r1").click()
    switch_to(page, "Bo")
    choose_layout(page, "table")
    page.locator("[data-unit=r1]").click(position={"x": 60, "y": 5})
    expect(page.get_by_test_id("own-left-out")).to_contain_text("Frustration")
    code(page, "Joy").click()
    # What Bo says now is new, and counts.
    expect(page.get_by_test_id("own-left-out")).to_have_count(0)
    mine = page.locator("[data-unit=r1]").get_by_test_id("my-codes")
    expect(mine).to_have_text("Joy")
    screen(page, "Project info")
    expect(page.get_by_test_id("nothing-left-out")).to_be_visible()


def test_everything_a_coder_did_is_left_out(page: Page, app_url: str) -> None:
    open_fixture(page, app_url, "Bo")
    choose_layout(page, "focus")
    page.get_by_label("Write a comment").fill("Who says so?")
    page.get_by_role("button", name="Comment", exact=True).click()
    expect(page.get_by_test_id("comment-text")).to_have_text("Who says so?")
    switch_to(page, "Ana")
    page.get_by_role("button", name="Reply").click()
    page.get_by_label(re.compile("^Reply")).last.fill("I do.")
    page.get_by_role("button", name="Reply", exact=True).last.click()
    expect(page.get_by_test_id("comment-text")).to_have_count(2)
    before = codes_csv(page)

    screen(page, "Project info")
    expect(coder_row(page, "Bo").get_by_role("cell")).to_have_text(
        ["Bo", "5", "0", "Leave out…"], use_inner_text=True
    )
    button = coder_row(page, "Bo").get_by_role("button", name="Leave out everything Bo did…")
    leave_out(page, button, "Leave out everything Bo did?")
    expect(coder_row(page, "Bo").get_by_role("cell")).to_have_text(["Bo", "0", "5", ""])
    expect(entries(page)).to_contain_text("Everything Bo had done by")
    expect(entries(page)).to_contain_text("5 units, 1 comment")
    assert "bo-0002" not in codes_csv(page)
    # Nothing in Bo's file changes: it is Ana who said so.
    assert "left_out" not in coder_file(page, "bo-0002")
    screen(page, "Project info")
    expect(page.get_by_test_id("comment")).to_have_text(
        [re.compile("Comment left out"), re.compile(r"I do\.")]
    )

    # Bo is told, and what Bo does from now on counts.
    switch_to(page, "Bo")
    notice = page.get_by_test_id("own-left-out")
    expect(notice).to_contain_text("Ana left out everything you had done until")
    page.get_by_role("button", name="Next", exact=True).click()
    code(page, "Frustration").click()
    expect(notice).to_have_count(0)
    page.get_by_role("button", name="Previous", exact=True).click()
    notice.get_by_role("button", name="Count all of it again").click()
    expect(notice).to_have_count(0)
    expect_applied(page, "Frustration")
    after = codes_csv(page)
    assert after.replace("r2,bo-0002,Frustration,Affect", "r2,bo-0002,Joy,Affect") == before


def test_an_import_is_left_out(page: Page, app_url: str) -> None:
    files = fixture_files()
    data = json.loads(files["data/d_0000000001.json"])
    data["batch"] = "d_0000000002"
    data["import"]["sources"][0]["name"] = "more.csv"
    fields = {"text": "Later.", "condition": "control"}
    data["units"] = [{"id": f"s{n}", "fields": fields} for n in range(2)]
    files["data/d_0000000002.json"] = json.dumps(data).encode()
    bring_in(page, app_url, zipped("study.zip", files))
    choose_coder(page, "Ana")
    choose_layout(page, "table")
    expect(page.get_by_test_id("unit")).to_have_count(9)

    screen(page, "Project info")
    batches = page.get_by_test_id("batch")
    button = batches.get_by_role("button", name="Leave out the units from more.csv…")
    leave_out(page, button, "Leave out the 2 units from more.csv?")
    expect(batches.last).to_contain_text("Left out by Ana")
    # A project keeps one import that counts.
    expect(batches.get_by_role("button", name=re.compile("Leave out"))).to_have_count(0)
    screen(page, "Project info")
    expect(page.get_by_test_id("unit")).to_have_count(7)
    screen(page, "Project info")
    page.get_by_role("button", name="Bring back 2 units from more.csv").click()
    screen(page, "Project info")
    expect(page.get_by_test_id("unit")).to_have_count(9)


def test_ones_own_work_is_left_out_and_counted_again(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    choose_layout(page, "focus")
    before = codes_csv(page)
    screen(page, "Project info")
    button = coder_row(page, "Ana").get_by_role("button", name="Leave out everything you did…")
    leave_out(page, button, "Leave out everything you did?")
    expect(button).to_have_count(0)
    # The keyboard goes on where it can be brought back.
    expect(page.locator("#left-out")).to_be_focused()
    assert "ana-0001" not in codes_csv(page)
    entries(page).get_by_role("button", name="Bring back").click()
    expect(entries(page)).to_have_count(0)
    assert codes_csv(page) == before
