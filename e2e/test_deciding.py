"""Deciding in the merge viewer (SPEC §3.9): every way to settle a change, by hand, by key and for
a whole list, and what the viewer says of the file itself. What a decision comes to is tested in the
core; the whole way of a merge in test_merge.py."""

import json
import time
from collections.abc import Callable

from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    apply,
    bring_in,
    choose_coder,
    code,
    create_project,
    edit,
    finish_merge,
    fixture_files,
    introduce,
    join_as,
    leave,
    node,
    open_fixture,
    open_merge,
    others,
    project_file,
    saved,
    screen,
    take_up,
    zipped,
)
from merge_screen import DAMAGE, counts, item, listed, show, shown

NAME = 'Café notes, "pilot"'  # of the export fixture


def test_a_name_written_anew_counts_from_the_first_letter(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    edit(ana, "Joy", "Name", "Glee")
    edit(bo, "Joy", "Name", "Bliss")
    take_up(ana, project_file(bo))
    counts(ana, "1 to decide · 0 to take in · 0 left out")
    detail = shown(ana)
    merge = ana.get_by_role("main").get_by_role("button", name="Merge", exact=True)
    expect(merge).to_be_disabled()
    detail.get_by_label("Write it").check()
    # It starts from one's own.
    field = detail.get_by_role("textbox", name="written anew")
    expect(field).to_have_value("Glee")
    counts(ana, "1 to take in · 0 left out")
    # Without a name there is nothing to merge, and it says why.
    field.press("Control+a")
    field.press("Backspace")
    expect(field).to_have_value("")
    expect(detail).to_contain_text("A name cannot be empty.")
    expect(merge).to_be_disabled()
    # A key that is pressed in a field is written there.
    field.press_sequentially("tl")
    expect(field).to_have_value("tl")
    expect(merge).to_be_enabled()
    expect(detail).not_to_contain_text("A name cannot be empty.")

    # Whatever else is chosen, also with a key, takes its place.
    field.press("Escape")
    ana.keyboard.press("t")
    expect(detail.get_by_label("Use Bo's")).to_be_checked()
    expect(field).to_have_count(0)
    ana.keyboard.press("l")
    expect(detail.get_by_label("Keep yours")).to_be_checked()
    detail.get_by_label("Write it").check()
    field.fill("Delight itself")
    # Nobody has to leave the field first.
    finish_merge(ana, "1 change came in.")
    screen(ana, "Merge")
    expect(node(ana, "Delight itself")).to_have_count(1)


def test_a_new_code_is_the_same_as_one_of_mine(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    add_node(ana, "code", "Calm")
    edit(ana, "Calm", "Description", "Not upset")
    add_node(bo, "code", "calm", inside="Affect")
    edit(bo, "calm", "Description", "At ease")
    apply(bo, "calm", "r6")
    file = project_file(bo)
    take_up(ana, file)
    detail = shown(ana)
    expect(detail.get_by_test_id("why")).to_contain_text("Is it the same?")
    same = detail.get_by_label("The same as one of yours")
    same.check()
    # It is described differently: one of the two has to be chosen.
    descriptions = detail.get_by_test_id("descriptions")
    expect(descriptions).to_contain_text("Which description?")
    counts(ana, "1 to decide · 1 to take in · 0 left out")
    descriptions.get_by_label("Bo's").check()
    counts(ana, "2 to take in · 0 left out")
    expect(descriptions.get_by_label("Bo's")).to_be_checked()

    # Or it is a code of its own after all.
    detail.get_by_label("Take in as a code of its own").check()
    expect(descriptions).to_have_count(0)
    expect(same).not_to_be_checked()
    counts(ana, "2 to take in · 0 left out")
    # Any other code of mine can be the one.
    same.check()
    which = detail.get_by_label("The code of yours that it is the same as")
    which.select_option(label="Joy (in Affect)")
    counts(ana, "2 to take in · 0 left out")
    finish_merge(ana, "2 changes came in.")
    screen(ana, "Merge")
    expect(others(ana, "r6")).to_contain_text("Joy")
    expect(node(ana, "calm")).to_have_count(0)
    expect(node(ana, "Calm")).to_have_count(1)


def test_keys_decide_while_a_code_is_being_chosen(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    add_node(bo, "code", "Relief")
    take_up(ana, project_file(bo))
    detail = shown(ana)
    same, own = (
        detail.get_by_label("The same as one of yours"),
        detail.get_by_label("Take in as a code of its own"),
    )
    # None of mine is like it, so there is one to choose first.
    for key, chosen in [("l", detail.get_by_label("Leave out")), ("t", own)]:
        same.check()
        expect(detail.get_by_role("combobox")).to_have_value("")
        expect(own).not_to_be_checked()
        ana.keyboard.press(key)
        expect(chosen).to_be_checked()
        expect(same).not_to_be_checked()
        expect(detail.get_by_role("combobox")).to_have_count(0)


def test_a_whole_list_is_decided_at_once(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    for browser, what in [(ana, "Ana"), (bo, "Bo")]:
        for name in ["Joy", "Process"]:
            edit(browser, name, "Description", f"What {what} says")
    apply(bo, "Joy", "r5", "r6")
    take_up(ana, project_file(bo))
    counts(ana, "2 to decide · 2 to take in · 0 left out")
    take, leave_out = (
        ana.get_by_role("button", name="Take in all"),
        ana.get_by_role("button", name="Leave out all"),
    )
    # What somebody was writing does not stay chosen.
    shown(ana).get_by_label("Write it").check()
    take.click()
    counts(ana, "4 to take in · 0 left out")
    expect(shown(ana).get_by_label("Use Bo's")).to_be_checked()
    leave_out.click()
    counts(ana, "2 to take in · 2 left out")
    # Of everything, what has to be decided stays as it is.
    show(ana, "Everything")
    leave_out.click()
    counts(ana, "0 to take in · 4 left out")
    take.click()
    counts(ana, "2 to take in · 2 left out")
    show(ana, "Left out")
    assert [what for _, what in listed(ana)] == ["out", "out"]


def test_changes_are_listed_by_who_made_them(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    apply(bo, "Joy", "r5", "r6")
    # Cy works in the same browser, so both are in one file.
    join_as(bo, "Cy")
    apply(bo, "Joy", "r6")
    take_up(ana, project_file(bo))
    counts(ana, "4 to take in · 0 left out")
    by = ana.get_by_label("Made by")
    by.select_option(label="Bo (2)")
    assert listed(ana) == [("coding", "in"), ("coding", "in")]
    ana.get_by_role("button", name="Leave out all").click()
    # Only what Bo made.
    counts(ana, "2 to take in · 2 left out")
    by.select_option(label="Everybody")
    assert sorted(what for _, what in listed(ana)) == ["in", "in", "out", "out"]


def test_a_long_list_has_pages(page: Page, new_browser: Callable[[], Page], app_url: str) -> None:
    create_project(page, app_url, "Ana", fixture="responses.csv", units=240)
    add_node(page, "code", "Joy")
    bo = new_browser()
    bring_in(bo, app_url, project_file(page))
    introduce(bo, "Bo")
    bo.locator("#select-all").click()
    code(bo, "Joy").click()
    saved(bo)
    take_up(page, project_file(bo))
    pager = page.get_by_test_id("merge-pager")
    here = page.locator("[data-testid=merge-item][aria-current=true]")
    expect(pager).to_contain_text("Page 1 of 5")
    expect(page.get_by_test_id("merge-item")).to_have_count(50)
    for key, at in [("j", 2), ("k", 1), ("ArrowRight", 2), ("ArrowLeft", 1), ("ArrowLeft", 1)]:
        page.keyboard.press(key)
        expect(pager).to_contain_text(f"Page {at} of 5")
        expect(here).to_be_focused()
    # The arrows go on from one page to the next, and back to the end of the one before.
    page.get_by_test_id("merge-item").last.click()
    page.keyboard.press("ArrowDown")
    expect(pager).to_contain_text("Page 2 of 5")
    expect(page.get_by_test_id("merge-item").first).to_be_focused()
    page.keyboard.press("ArrowUp")
    expect(pager).to_contain_text("Page 1 of 5")
    expect(page.get_by_test_id("merge-item").last).to_be_focused()
    pager.get_by_role("button", name="Next page").click()
    expect(pager).to_contain_text("Page 2 of 5")


def test_the_next_one_to_decide_is_found_from_anywhere(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    for browser, what in [(ana, "Ana"), (bo, "Bo")]:
        for name in ["Joy", "Process"]:
            edit(browser, name, "Description", f"What {what} says")
    apply(bo, "Joy", "r6")
    take_up(ana, project_file(bo))
    show(ana, "Codings")
    following = ana.get_by_role("button", name="Next to decide")
    for name in ["Joy", "Process", "Joy"]:
        following.click()
        expect(shown(ana).get_by_role("heading").first).to_contain_text(name)
        expect(item(ana, name)).to_be_focused()
    for _ in range(2):
        ana.keyboard.press("l")
        if following.count():
            following.click()
    expect(following).to_have_count(0)


def test_a_note_is_kept_as_it_is_written(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    apply(bo, "Joy", "r6")
    take_up(ana, project_file(bo))
    note = shown(ana).get_by_label("A note for Bo")
    note.fill("Really?")
    # Pasted with a character that no comment can have: it says so, and the text stays to be put
    # right. Not every browser lets one type such a thing, or Playwright.
    pasted = "Really?\u0007 Why?"
    note.evaluate(
        """(field, text) => {
          field.value = text;
          field.dispatchEvent(new InputEvent("input", { bubbles: true }));
        }""",
        pasted,
    )
    expect(shown(ana).get_by_role("alert")).to_contain_text("This note is not kept")
    expect(note).to_have_value(pasted)
    note.fill("Why?")
    expect(shown(ana).get_by_role("alert")).to_have_count(0)
    finish_merge(ana, "1 change came in.")
    screen(ana, "Merge")
    row = ana.locator("[data-testid=unit][data-unit=r6]")
    row.get_by_role("button", name="1 comment").click()
    expect(ana.get_by_role("dialog").get_by_test_id("comment-text")).to_have_text("Why?")


def test_the_viewer_says_what_is_odd_about_a_file(ana_and_bo: tuple[Page, Page]) -> None:
    ana, _ = ana_and_bo
    edit(ana, "Joy", "Description", "Being glad")
    made = fixture_files()
    later = int(time.time() * 1000) + 50 * 3_600_000
    bos = json.loads(made["coders/bo-0002.json"])
    bos["units"]["r5"] = {"codes": {"t": later, "v": ["c_0000000002"]}}
    made["coders/bo-0002.json"] = json.dumps(bos).encode()
    take_up(ana, zipped("ahead.zip", made))
    counts(ana, "1 to take in · 0 left out")
    expect(ana.get_by_test_id("unseen")).to_have_text("The file does not have 1 change of yours.")
    expect(ana.get_by_role("main")).to_contain_text("The clock of Bo was far ahead")
    finish_merge(ana, "1 change came in.")
    # Whoever opens the project from then on is told, too.
    leave(ana)
    ana.get_by_role("button", name=f"Open {NAME}").click()
    choose_coder(ana, "Ana")
    expect(ana.get_by_text("The clock of Bo's computer is about 50 hours ahead.")).to_be_visible()


def test_a_file_of_a_newer_version_is_not_merged(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    newer = fixture_files()
    project = newer["project.json"].replace(b'"version": "1.0"', b'"version": "99.0"')
    assert project != newer["project.json"]
    take_up(page, zipped("newer.zip", newer | {"project.json": project}))
    expect(page.get_by_test_id("merge-error")).to_contain_text("Annotation Station 99.0")
    expect(page.get_by_role("button", name="Choose a project file…")).to_be_visible()


def test_a_merge_that_cannot_be_read_any_more_is_discarded(ana_and_bo: tuple[Page, Page]) -> None:
    ana, bo = ana_and_bo
    apply(bo, "Joy", "r6")
    file = project_file(bo)
    take_up(ana, file)
    counts(ana, "1 to take in · 0 left out")
    leave(ana)
    ana.evaluate(DAMAGE)
    ana.get_by_role("button", name=f"Open {NAME}").click()
    choose_coder(ana, "Ana")
    # It says so each time, until something is done about it.
    error = ana.get_by_test_id("merge-error")
    for _ in range(2):
        open_merge(ana)
        expect(error).to_be_visible()
        screen(ana, "Merge")
    open_merge(ana)
    error.get_by_role("button", name="Discard the file").click()
    expect(error).to_have_count(0)
    take_up(ana, file)
    counts(ana, "1 to take in · 0 left out")
    finish_merge(ana, "1 change came in.")
