"""Merging project files (SPEC §3.8 to §3.10) by people who each have a browser of their own:
going through what is new, deciding, and what comes of it. Which changes there are, and what comes
out for each decision, is tested in the core; that a merge is stored completely or not at all,
whenever the browser closes, in web/tests/replacing.test.ts."""

import json
from collections.abc import Callable

import pytest
from playwright.sync_api import Locator, Page, expect

from helpers import (
    add_node,
    apply,
    choose_coder,
    choose_layout,
    coder_files,
    download,
    finish_merge,
    fixture_files,
    leave,
    node,
    node_action,
    open_export,
    open_fixture,
    open_merge,
    project_file,
    read_file,
    saved,
    take_up,
    zipped,
    zipped_fixture,
)
from test_compare import RECORD_WRITES
from test_projects import FAILING_WRITES

NAME = 'Café notes, "pilot"'  # of the export fixture


@pytest.fixture
def team(page: Page, new_browser: Callable[[], Page], app_url: str) -> tuple[Page, Page]:
    """Ana's browser and Bo's, each with a copy of the project that both have coded so far."""
    bo = new_browser()
    for browser, name in [(page, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
    return page, bo


def edit(page: Page, name: str, field: str, text: str) -> None:
    """Writes the name or description of a code or group anew."""
    node_action(page, name, "Edit…")
    page.get_by_label(field, exact=True).fill(text)
    page.get_by_role("button", name="Save").click()
    expect(page.get_by_role("dialog")).to_have_count(0)


def delete(page: Page, name: str) -> None:
    node_action(page, name, "Delete…")
    dialog = page.locator("[role=dialog], [role=alertdialog]")
    dialog.get_by_role("button", name="Delete").click()
    expect(dialog).to_have_count(0)


def screen(page: Page, name: str) -> None:
    """Opens or closes what takes the place of the units."""
    page.get_by_role("banner").get_by_role("button", name=name).click()


def agree(page: Page, unit: str, name: str) -> None:
    """Sets the consensus of a unit to what a coder said."""
    screen(page, "Compare")
    row = page.locator(f"[data-testid=compare-row][data-unit='{unit}']")
    row.get_by_role("button", name=f"Use {name}'s").click()
    expect(row.get_by_test_id("consensus-by")).to_be_visible()
    screen(page, "Compare")


def counts(page: Page, text: str) -> None:
    expect(page.get_by_test_id("merge-counts")).to_have_text(text)


def show(page: Page, kind: str) -> None:
    kinds = page.get_by_role("navigation", name="Changes")
    kinds.get_by_role("button", name=kind).click()
    expect(kinds.locator("[aria-current=true]")).to_contain_text(kind)


def listed(page: Page) -> list[tuple[str, str]]:
    """What the changes in the list are about, and what becomes of them."""
    expect(page.get_by_test_id("merge-list")).to_be_visible()
    read = "els => els.map(e => [e.dataset.about, e.dataset.outcome])"
    return [(about, what) for about, what in page.get_by_test_id("merge-item").evaluate_all(read)]


def item(page: Page, text: str) -> Locator:
    return page.get_by_test_id("merge-item").filter(has_text=text)


def shown(page: Page) -> Locator:
    """The change that is shown in full."""
    return page.get_by_test_id("merge-detail")


def others(page: Page, unit: str) -> Locator:
    """The codes of the others on a unit of the table."""
    return page.locator(f"[data-testid=unit][data-unit='{unit}']").get_by_test_id("other-codes")


def files(page: Page) -> dict[str, dict]:
    """The coders' files, which are all of a project that ever changes."""
    return {name: json.loads(read_file(page, f"coders/{name}")) for name in coder_files(page)}


def results(page: Page) -> dict[str, bytes]:
    """What comes out for a paper."""
    dialog = open_export(page)
    made = dict(download(page, f"Download {what}") for what in ["Codes", "Codebook"])
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    screen(page, "Agreement")
    expect(page.get_by_test_id("agreement")).to_be_visible()
    name, made_too = download(page, "Download CSV")
    screen(page, "Agreement")
    return made | {name: made_too}


def test_a_file_without_conflicts_is_merged_with_two_clicks(team: tuple[Page, Page]) -> None:
    ana, bo = team
    add_node(bo, "code", "Relief")
    apply(bo, "Relief", "r6")
    file = project_file(bo)

    take_up(ana, file)
    expect(ana.get_by_role("heading", name="Merge Bo's file")).to_be_visible()
    counts(ana, "2 to take in · 0 left out")
    assert listed(ana) == [("new_node", "in"), ("coding", "in")]
    finish_merge(ana, "2 changes came in.")
    screen(ana, "Merge")
    expect(others(ana, "r6")).to_contain_text("Relief")

    # There is nothing more to it, nor to an older file.
    for again in [file, zipped_fixture()]:
        take_up(ana, again)
        expect(ana.get_by_test_id("nothing-new")).to_contain_text(f"Nothing new in {again['name']}")
    # Bo has everything that Ana has: merging adds nothing of its own.
    take_up(bo, project_file(ana))
    expect(bo.get_by_test_id("nothing-new")).to_be_visible()
    assert results(ana) == results(bo)


def test_what_somebody_leaves_out_reaches_whoever_did_it(team: tuple[Page, Page]) -> None:
    ana, bo = team
    apply(bo, "Joy", "r6")
    take_up(ana, project_file(bo))
    shown(ana).get_by_label("Leave out").check()
    counts(ana, "0 to take in · 1 left out")
    shown(ana).get_by_label("A note for Bo").fill("They only say that they do not know.")
    finish_merge(ana, "and 1 was left out.")
    screen(ana, "Merge")
    expect(others(ana, "r6")).not_to_contain_text("Joy")
    screen(ana, "Project info")
    expect(ana.get_by_test_id("left-out")).to_contain_text("Bo's work on 1 unit")

    take_up(bo, project_file(ana))
    assert listed(bo) == [("coding", "in"), ("comment", "in")]
    expect(item(bo, "your coding left out")).to_have_count(1)
    expect(item(bo, "They only say")).to_have_count(1)
    finish_merge(bo, "2 changes came in.")
    screen(bo, "Merge")
    bo.locator("[data-testid=unit][data-unit=r6]").click(position={"x": 60, "y": 5})
    expect(bo.get_by_test_id("own-left-out")).to_contain_text("Joy")
    screen(ana, "Project info")
    assert results(ana) == results(bo)


def tab_to(page: Page, target: Locator, key: str = "Tab") -> None:
    """Goes to something with the Tab key, or backwards with "Shift+Tab"."""
    for _ in range(40):
        if target.evaluate("e => e === document.activeElement"):
            return
        page.keyboard.press(key)
    raise AssertionError(f"{key} does not get there")


def test_conflicts_are_settled_and_a_merge_is_finished_by_keyboard(
    team: tuple[Page, Page],
) -> None:
    ana, bo = team
    # Both describe a code; Bo deletes one that Ana renames; both make another; they agree on
    # something different for a unit.
    edit(ana, "Joy", "Description", "Being glad")
    edit(ana, "=1+1", "Name", "Sum")
    add_node(ana, "code", "Calm")
    agree(ana, "r5", "Ana")
    edit(bo, "Joy", "Description", "Being happy")
    delete(bo, "=1+1")
    add_node(bo, "code", "calm", inside="Affect")
    apply(bo, "calm", "r5")
    agree(bo, "r5", "Bo")

    key = ana.keyboard.press
    screen(ana, "Merge")
    tab_to(ana, ana.get_by_role("button", name="Choose a project file…"))
    with ana.expect_file_chooser() as chooser:
        key("Enter")
    chooser.value.set_files(project_file(bo))
    counts(ana, "4 to decide · 1 to take in · 0 left out")
    expect(ana.locator("[data-testid=merge-item][aria-current=true]")).to_be_focused()
    merge = ana.get_by_role("main").get_by_role("button", name="Merge", exact=True)
    expect(merge).to_be_disabled()
    detail = shown(ana)

    # The description: the second of the values to choose from, and why.
    expect(detail.get_by_test_id("why")).to_contain_text("neither knew of the other")
    tab_to(ana, detail.get_by_role("radio").first)
    key("ArrowDown")
    expect(detail.get_by_label("Use Bo's")).to_be_checked()
    key("n")
    ana.keyboard.type("Yours is shorter.")
    key("Escape")
    expect(item(ana, "Joy")).to_be_focused()
    counts(ana, "3 to decide · 2 to take in · 0 left out")
    # The code both made.
    key("u")
    expect(detail.get_by_test_id("why")).to_contain_text("Is it the same?")
    tab_to(ana, detail.get_by_role("radio").first)
    key("Space")
    counts(ana, "2 to decide · 3 to take in · 0 left out")
    # The renamed code: `l` leaves out the deletion.
    key("u")
    expect(detail.get_by_test_id("why")).to_contain_text("did not know that your copy changed")
    key("l")
    counts(ana, "1 to decide · 3 to take in · 1 left out")
    # The consensus: `t` takes theirs.
    key("u")
    expect(detail.get_by_test_id("why")).to_contain_text("agreed on something different")
    key("t")
    counts(ana, "4 to take in · 1 left out")

    # All of it is there to go through, up and down.
    tab_to(ana, ana.get_by_role("button", name="Everything"), "Shift+Tab")
    key("Enter")
    everything = listed(ana)
    assert len(everything) == 5
    assert everything[-2:] == [("coding", "in"), ("consensus", "in")]
    for _ in everything:
        key("ArrowDown")
    expect(item(ana, "Calm").last).to_be_focused()
    key("ArrowUp")
    expect(detail).to_contain_text("Codes and flag")
    tab_to(ana, merge, "Shift+Tab")
    key("Enter")
    expect(ana.get_by_test_id("last-merge")).to_contain_text(
        "4 changes came in, and 1 was left out."
    )
    # What one can do next is right there.
    expect(ana.get_by_role("heading", name="Merged Bo's file")).to_be_focused()

    screen(ana, "Merge")
    for name, times in {"Sum": 1, "=1+1": 0, "Calm": 1, "calm": 0}.items():
        expect(node(ana, name)).to_have_count(times)
    expect(others(ana, "r5")).to_contain_text("Calm")
    # Bo takes over what Ana decided, and both have the same.
    take_up(bo, project_file(ana))
    expect(item(bo, "Yours is shorter.")).to_have_count(1)
    finish_merge(bo, "came in.")
    assert results(ana) == results(bo)


@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
def test_a_merge_can_wait_until_later(team: tuple[Page, Page]) -> None:
    ana, bo = team
    for name in ["Joy", "Process"]:
        edit(ana, name, "Description", f"What Ana says of {name}")
        edit(bo, name, "Description", f"What Bo says of {name}")
    take_up(ana, project_file(bo))
    counts(ana, "2 to decide · 0 to take in · 0 left out")
    for _ in range(2):
        shown(ana).get_by_label("Use Bo's").check()
        ana.keyboard.press("u")
    counts(ana, "2 to take in · 0 left out")
    ana.get_by_role("button", name="Finish later").click()
    expect(ana.get_by_test_id("merge-unfinished")).to_be_visible()

    # Ana goes on, also with what was decided, and the browser is closed.
    edit(ana, "Joy", "Description", "What Ana says now")
    saved(ana)
    leave(ana)
    ana.reload()
    ana.get_by_role("button", name=f"Open {NAME}").click()
    choose_coder(ana, "Ana")
    expect(ana.get_by_test_id("merge-unfinished")).to_be_visible()
    open_merge(ana)
    # What changed since is asked again; the rest stays decided.
    counts(ana, "1 to decide · 1 to take in · 0 left out")
    expect(shown(ana)).to_contain_text("What Ana says now")
    shown(ana).get_by_label("Keep yours").check()
    finish_merge(ana, "1 change came in, and 1 was left out.")
    expect(ana.get_by_test_id("merge-unfinished")).to_have_count(0)


def test_a_merge_can_be_undone_and_done_again_otherwise(team: tuple[Page, Page]) -> None:
    ana, bo = team
    apply(bo, "Joy", "r5", "r6")
    before = files(ana)
    take_up(ana, project_file(bo))
    counts(ana, "2 to take in · 0 left out")
    finish_merge(ana, "2 changes came in.")
    merged = files(ana)
    assert merged != before

    ana.get_by_role("button", name="Undo this merge…").click()
    ana.get_by_role("dialog").get_by_role("button", name="Go back").click()
    # The file is there again, to decide something else about it.
    counts(ana, "2 to take in · 0 left out")
    assert files(ana) == before
    expect(ana.locator("[data-testid=merge-item][aria-current=true]")).to_be_focused()
    ana.keyboard.press("l")
    counts(ana, "1 to take in · 1 left out")
    finish_merge(ana, "1 change came in, and 1 was left out.")
    assert files(ana) != merged

    # Each time, the state before was kept; also the one that was gone back from.
    earlier = ana.get_by_test_id("earlier")
    expect(earlier).to_have_count(3)
    expect(earlier.nth(1)).to_contain_text("Before Ana went back to")
    earlier.nth(1).get_by_role("button", name="Go back").click()
    ana.get_by_role("dialog").get_by_role("button", name="Go back").click()
    expect(earlier).to_have_count(4)
    assert files(ana) == merged


def test_only_files_of_this_project_can_be_merged(page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    before = files(page)
    other = {
        path: content.replace(b"p_0000000001", b"p_0000000002")
        for path, content in fixture_files().items()
    }
    for chosen, reason in [
        (zipped("photos.zip", {"a.txt": b"x"}), '"a.txt", which is not part of a project'),
        ({"name": "no.zip", "mimeType": "application/zip", "buffer": b"x"}, "not a readable"),
        (zipped("other.zip", other), "another project"),
    ]:
        take_up(page, chosen)
        expect(page.get_by_test_id("merge-error")).to_contain_text(reason)
    drop(page, zipped_fixture(), zipped_fixture())
    expect(page.get_by_test_id("merge-error")).to_have_text("Merge one project file at a time.")
    assert files(page) == before
    # The right one can be chosen after that.
    take_up(page, zipped_fixture())
    expect(page.get_by_test_id("nothing-new")).to_be_visible()
    expect(page.get_by_test_id("merge-error")).to_have_count(0)


def drop(page: Page, *files: dict) -> None:
    """Drags files into the window and lets them go."""
    data = page.evaluate_handle(
        """(files) => {
          const data = new DataTransfer();
          for (const [name, bytes] of files)
            data.items.add(new File([new Uint8Array(bytes)], name));
          return data;
        }""",
        [[file["name"], list(file["buffer"])] for file in files],
    )
    page.dispatch_event("body", "dragover", {"dataTransfer": data})
    expect(page.get_by_text("Drop a project file to merge it")).to_be_visible()
    page.dispatch_event("body", "drop", {"dataTransfer": data})
    expect(page.get_by_text("Drop a project file to merge it")).to_have_count(0)


def test_a_dropped_file_is_merged_and_one_waits_for_another(team: tuple[Page, Page]) -> None:
    ana, bo = team
    apply(bo, "Joy", "r6")
    first = project_file(bo)
    add_node(bo, "code", "Relief")
    second = project_file(bo) | {"name": "second.zip"}

    # From wherever one is in the project.
    drop(ana, first)
    counts(ana, "1 to take in · 0 left out")
    ana.keyboard.press("l")
    counts(ana, "0 to take in · 1 left out")
    # The same one again changes nothing.
    drop(ana, first)
    counts(ana, "0 to take in · 1 left out")

    dialog = ana.get_by_role("dialog", name="Merge second.zip instead?")
    drop(ana, second)
    dialog.get_by_role("button", name="Keep the other").click()
    counts(ana, "0 to take in · 1 left out")
    drop(ana, second)
    dialog.get_by_role("button", name="Merge the new one").click()
    counts(ana, "2 to take in · 0 left out")

    ana.get_by_role("button", name="Discard…").click()
    ana.get_by_role("dialog").get_by_role("button", name="Discard").click()
    expect(ana.get_by_role("button", name="Choose a project file…")).to_be_visible()
    expect(ana.get_by_role("heading", name="Merge", exact=True)).to_be_focused()
    expect(ana.get_by_test_id("merge-unfinished")).to_have_count(0)


def test_going_through_a_merge_writes_nothing_of_the_project(team: tuple[Page, Page]) -> None:
    """SECURITY.md §6.5, watched where the browser hands out file access."""
    ana, bo = team
    apply(bo, "Joy", "r5", "r6")
    file = project_file(bo)
    ana.evaluate(RECORD_WRITES)
    take_up(ana, file)
    counts(ana, "2 to take in · 0 left out")
    ana.keyboard.press("l")
    shown(ana).get_by_label("A note for Bo").fill("Why?")
    ana.get_by_role("button", name="Finish later").click()
    leave(ana)
    assert set(ana.evaluate("window.__touched")) == {"theirs.zip", "merge.json"}


def test_a_merge_that_cannot_be_stored_changes_nothing(team: tuple[Page, Page]) -> None:
    ana, bo = team
    apply(bo, "Joy", "r6")
    take_up(ana, project_file(bo))
    counts(ana, "1 to take in · 0 left out")
    before = files(ana)
    ana.evaluate(FAILING_WRITES)
    ana.get_by_role("main").get_by_role("button", name="Merge", exact=True).click()
    expect(ana.get_by_test_id("merge-error")).to_contain_text("injected failure")
    assert files(ana) == before
    counts(ana, "1 to take in · 0 left out")
    ana.evaluate("window.__failWrites = false")
    finish_merge(ana, "1 change came in.")
    assert files(ana) != before


def test_a_long_list_of_changes_fits_the_window(team: tuple[Page, Page]) -> None:
    ana, bo = team
    add_node(bo, "code", "Relief")
    apply(bo, "Relief", "r1", "r2", "r,3", "r4", "r5", "r6", "r7")
    take_up(ana, project_file(bo))
    changes = ana.get_by_test_id("merge-item")
    expect(changes).to_have_count(8)
    longer = "e => e.scrollHeight > e.clientHeight"
    ana.set_viewport_size({"width": 1280, "height": 570})
    assert ana.get_by_test_id("merge-list").evaluate(longer)
    assert not ana.locator("html").evaluate(longer)

    # At 200% zoom on a small screen, the page scrolls, too, so that the bars leave room.
    ana.set_viewport_size({"width": 680, "height": 330})
    assert ana.locator("html").evaluate(longer)
    whole = 0.95  # but for a fraction of a pixel
    changes.first.focus()
    for change in changes.all()[1:]:
        ana.keyboard.press("ArrowDown")
        expect(change).to_be_focused()
        expect(change).to_be_in_viewport(ratio=whole)
    ana.keyboard.press("n")
    expect(ana.get_by_label("A note for Bo")).to_be_in_viewport(ratio=whole)
    # Nothing is cut off beside the unit either.
    screen(ana, "Merge")
    choose_layout(ana, "focus")
    steps = ana.get_by_test_id("unit-steps")
    assert not steps.evaluate("e => e.scrollWidth > e.clientWidth")


def test_one_goes_through_what_was_coded_differently(team: tuple[Page, Page]) -> None:
    ana, bo = team
    apply(ana, "Joy", "r6")
    apply(bo, "Frustration", "r5", "r6")
    take_up(ana, project_file(bo))
    show(ana, "Unlike mine")
    assert listed(ana) == [("coding", "in"), ("coding", "in")]
    # Leaving out whoever disagrees is not offered for all of them at once.
    expect(ana.get_by_role("button", name="Leave out all")).to_have_count(0)
    finish_merge(ana, "2 changes came in.")

    ana.get_by_role("button", name="Go through 2 units coded differently").click()
    rows = ana.get_by_test_id("compare-row")
    expect(rows).to_have_count(2)
    expect(ana.get_by_label("Units", exact=True)).to_have_value("merged")
    rows.first.get_by_role("button", name="Use Bo's").click()
    expect(rows.first.get_by_test_id("consensus")).to_contain_text("Frustration")
    # The codings stay as they are, so the two still differ there.
    expect(rows).to_have_count(2)
