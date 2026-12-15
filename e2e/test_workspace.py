"""The workspace: the acceptance criteria of SPEC §4, §5 and §6 (milestone M4), except
those about code renderers (M5)."""

import csv
import json
import re

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    changed_setup,
    choose_layout,
    code,
    coder_file,
    coder_files,
    create_project,
    filter_by_code,
    filter_menu,
    join_as,
    my_codings,
    node,
    node_action,
    open_picker,
    read_file,
    reopen_as,
    shown_units,
    sync_now,
    write_file,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

ROWS = list(csv.DictReader((FIXTURES / "responses.csv").open()))
# The sync cycle (web/src/lib/session/driver.ts), plus a second for the page to redraw.
CYCLE_MS = 6_000


def start(page: Page, app_url: str, name: str = "Alex") -> str:
    return create_project(page, app_url, name, fixture="responses.csv", units=len(ROWS))


def unit(page: Page, unit_id: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit_id}']")


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


# --- SPEC §4 ------------------------------------------------------------------


def test_a_unit_can_be_coded_uncoded_annotated_and_flagged_by_keyboard(
    page: Page, app_url: str
) -> None:
    me = start(page, app_url)
    add_node(page, "code", "Joy")
    page.keyboard.press("ArrowDown")  # the first unit becomes active
    first = unit(page, "r2")
    expect(first).to_have_class(re.compile("bg-accent"))
    open_picker(page)
    page.keyboard.type("Joy")
    page.keyboard.press("Enter")
    page.keyboard.press("Escape")
    expect(first.get_by_test_id("my-codes")).to_contain_text("Joy")
    open_picker(page)
    page.keyboard.press("Enter")  # the picker opens on the first code again: Joy, which is on
    page.keyboard.press("Escape")
    expect(first.get_by_test_id("my-codes")).not_to_contain_text("Joy")
    page.keyboard.press("n")
    expect(page.get_by_role("textbox", name="Write a comment")).to_be_focused()
    page.keyboard.type("Said by keyboard")
    page.keyboard.press("Control+Enter")
    expect(page.get_by_role("dialog").get_by_test_id("comment-text")).to_have_text(
        "Said by keyboard"
    )
    page.keyboard.press("Escape")
    page.keyboard.press("f")
    saved(page)
    regs = coder_file(page, me)["units"]["r2"]
    assert [c["v"]["text"] for c in regs["comments"].values()] == ["Said by keyboard"]
    assert regs["discuss"]["v"] is True
    assert regs["codes"]["v"] == []


def test_the_keyboard_turns_pages_moves_and_selects(page: Page, app_url: str) -> None:
    start(page, app_url)
    pager = page.get_by_test_id("pager")
    expect(pager).to_contain_text("Page 1 of 5")
    page.keyboard.press("j")
    expect(pager).to_contain_text("Page 2 of 5")
    page.keyboard.press("ArrowRight")
    page.keyboard.press("k")
    page.keyboard.press("ArrowLeft")
    expect(pager).to_contain_text("Page 1 of 5")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("ArrowUp")
    page.keyboard.press("x")
    expect(page.get_by_test_id("selected")).to_have_text("1 selected")
    expect(page.get_by_label("Select unit r3", exact=True)).to_be_checked()
    # Keys typed into a text field stay there.
    page.keyboard.press("/")
    page.keyboard.type("xj")
    expect(page.get_by_label("Search")).to_have_value("xj")
    expect(page.get_by_test_id("selected")).to_have_text("1 selected")


def test_applying_a_code_to_200_selected_units_is_one_save(page: Page, app_url: str) -> None:
    me = start(page, app_url)
    add_node(page, "code", "Joy")
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="A column value").click()
        menu.get_by_label("Column").select_option("question")
        menu.get_by_label("Value").select_option(label="Q1 – 40")
        expect(menu.get_by_test_id("filter-count")).to_have_text("40 of 240 units shown")
    page.get_by_role("button", name="Select all 40 shown").click()
    expect(page.get_by_test_id("selected")).to_have_text("40 selected")
    # A selection outlives the filter it was made with.
    page.get_by_role("button", name='Remove filter: question is "Q1"').click()
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No codes").click()
    page.get_by_role("button", name="Select all 240 shown").click()
    for i in range(2, 42):
        page.get_by_label(f"Select unit r{i}", exact=True).click()
    expect(page.get_by_test_id("selected")).to_have_text("200 selected")
    code(page, "Joy").click()
    expect(node(page, "Joy").get_by_test_id("count")).to_have_text("200")
    saved(page)
    codings = my_codings(page, me)
    assert len(codings) == 200
    # One command, one stamp: written to the coder file together, in one save.
    assert len({r["t"] for r in codings.values()}) == 1


def test_codes_show_all_some_or_none_of_a_selection(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Joy")
    unit(page, "r2").click()
    code(page, "Joy").click()
    page.get_by_label("Select unit r2", exact=True).click()
    page.get_by_label("Select unit r3", exact=True).click()
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy (on some)")
    code(page, "Joy").click()
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy (applied)")
    expect(unit(page, "r3").get_by_test_id("my-codes")).to_contain_text("Joy")
    code(page, "Joy").click()
    expect(code(page, "Joy")).to_have_attribute("aria-label", "Joy")
    for unit_id in ("r2", "r3"):
        expect(unit(page, unit_id).get_by_test_id("my-codes")).not_to_contain_text("Joy")


def test_shift_click_selects_a_range(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_label("Select unit r3", exact=True).click()
    page.get_by_label("Select unit r7", exact=True).click(modifiers=["Shift"])
    expect(page.get_by_test_id("selected")).to_have_text("5 selected")


def test_other_coders_chips_update_within_a_cycle(context: BrowserContext, app_url: str) -> None:
    alex, bo = context.new_page(), context.new_page()
    start(alex, app_url)
    add_node(alex, "code", "Joy")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Joy")).to_be_visible(timeout=CYCLE_MS)
    unit(bo, "r2").click()
    code(bo, "Joy").click()
    saved(bo)  # Bo's file has changed
    others = unit(alex, "r2").get_by_test_id("other-codes")
    expect(others).to_contain_text("Bo", timeout=CYCLE_MS)
    expect(others).to_contain_text("Joy")
    # Counts per coder on hover.
    expect(node(alex, "Joy").get_by_test_id("count")).to_have_attribute(
        "title", re.compile("Bo: 1")
    )


def test_the_last_place_is_restored(page: Page, app_url: str) -> None:
    start(page, app_url)
    choose_layout(page, "focus")
    for key in ["ArrowRight", "j", "j", "j", "k", "ArrowLeft"]:
        page.keyboard.press(key)
    expect(page.get_by_test_id("position")).to_have_text(f"3 of {len(ROWS)}")
    # Remembered as a position, never a unit id (SECURITY.md §7).
    stored = page.evaluate(
        """() => Object.entries(localStorage)
            .filter(([k]) => k.startsWith("annotation-station/workspace/"))
            .map(([, v]) => JSON.parse(v))"""
    )
    assert stored == [{"position": 2, "layout": "focus", "groups": None, "sideBySide": None}]
    reopen_as(page, "responses", "Alex")
    expect(page.get_by_test_id("position")).to_have_text(f"3 of {len(ROWS)}")


def test_search_narrows_counts_and_highlights(page: Page, app_url: str) -> None:
    start(page, app_url)
    expected = sum(1 for r in ROWS if any("recursion" in v.lower() for v in r.values()))
    page.keyboard.press("/")
    page.keyboard.type("RECURSION")
    expect(page.get_by_test_id("match-count")).to_have_text(f"{expected} of {len(ROWS)} units")
    expect(page.locator("mark").first).to_have_text("recursion")
    page.keyboard.press("Escape")
    expect(page.get_by_test_id("match-count")).to_have_count(0)


# --- SPEC §5 ------------------------------------------------------------------


def tree(page: Page) -> list[str]:
    """The codebook panel as `id:level` rows, in order."""
    return page.get_by_test_id("node").evaluate_all(
        "els => els.map(e => `${e.dataset.node}:${e.getAttribute('aria-level')}`)"
    )


def names(page: Page) -> list[str]:
    return page.get_by_test_id("node").evaluate_all(
        "els => els.map(e => e.querySelector('button, span.font-medium').textContent.trim())"
    )


def test_codebook_actions_by_keyboard_and_mouse(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "group", "Affect")
    add_node(page, "code", "Joy")
    add_node(page, "code", "Fear")
    add_node(page, "code", "Calm", inside="Affect")
    expect(node(page, "Calm")).to_have_attribute("aria-level", "2")
    # Move by keyboard: into a group, then up and down within it.
    node_action(page, "Joy", "Move to…")
    page.get_by_label("Move into").select_option(label="Affect")
    page.get_by_role("button", name="Move", exact=True).click()
    expect(node(page, "Joy")).to_have_attribute("aria-level", "2")
    assert names(page) == ["Affect", "Calm", "Joy", "Fear"]
    node_action(page, "Joy", "Move up")
    expect(page.get_by_test_id("node").nth(1)).to_contain_text("Joy")
    node_action(page, "Joy", "Move down")
    expect(page.get_by_test_id("node").nth(2)).to_contain_text("Joy")
    # Move by dragging: between two nodes, then onto a group.
    node(page, "Fear").drag_to(node(page, "Affect"), target_position={"x": 40, "y": 2})
    expect(page.get_by_test_id("node").first).to_contain_text("Fear")
    node(page, "Fear").drag_to(node(page, "Affect"))
    expect(node(page, "Fear")).to_have_attribute("aria-level", "2")
    assert names(page) == ["Affect", "Calm", "Joy", "Fear"]
    # Rename, describe and recolor (mouse), then check it by keyboard.
    node_action(page, "Fear", "Edit…", mouse=True)
    page.get_by_label("Name", exact=True).fill("Worry")
    page.get_by_label("Description").fill("Expresses worry.")
    page.get_by_role("button", name="Color #c01c28").click()
    page.get_by_role("button", name="Save").click()
    expect(node(page, "Worry")).to_be_visible()
    node_action(page, "Worry", "Edit…")
    expect(page.get_by_label("Description")).to_have_value("Expresses worry.")
    expect(page.get_by_role("button", name="Color #c01c28")).to_have_attribute(
        "aria-pressed", "true"
    )
    page.keyboard.press("Escape")
    # Two live nodes with one name are both marked.
    add_node(page, "code", "Calm")
    expect(page.get_by_test_id("node").filter(has_text="duplicate")).to_have_count(2)


def test_deleting_a_group_and_restoring_it_returns_everything(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    a = start(alex, app_url)
    add_node(alex, "group", "Affect")
    add_node(alex, "code", "Joy", inside="Affect")
    add_node(alex, "code", "Calm", inside="Affect")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Calm")).to_be_visible(timeout=CYCLE_MS)
    unit(bo, "r5").click()
    code(bo, "Calm").click()
    saved(bo)
    for unit_id in ["r2", "r3", "r4"]:
        unit(alex, unit_id).click()
        code(alex, "Joy").click()
    saved(alex)
    expect(unit(alex, "r5").get_by_test_id("other-codes")).to_contain_text("Calm", timeout=CYCLE_MS)
    b = next(f.removesuffix(".json") for f in coder_files(alex) if f != f"{a}.json")
    before = {a: my_codings(alex, a), b: my_codings(alex, b)}
    shape = tree(alex)

    node_action(alex, "Affect", "Delete…")
    confirm = alex.get_by_role("dialog")
    expect(confirm).to_contain_text("the 2 codes beneath it")
    expect(confirm).to_contain_text("hides 4 codings across all coders")
    alex.get_by_role("button", name="Delete", exact=True).click()
    expect(node(alex, "Joy")).to_have_count(0)
    expect(unit(alex, "r2").get_by_test_id("my-codes")).not_to_contain_text("Joy")
    expect(node(bo, "Calm")).to_have_count(0, timeout=CYCLE_MS)
    expect(unit(bo, "r5").get_by_test_id("my-codes")).not_to_contain_text("Calm")

    trash = alex.get_by_test_id("trash")
    trash.get_by_text("Deleted / merged").click()
    expect(trash).to_contain_text("deleted by Alex")
    trash.get_by_role("button", name="Restore").click()
    assert tree(alex) == shape
    expect(unit(alex, "r2").get_by_test_id("my-codes")).to_contain_text("Joy")
    expect(unit(bo, "r5").get_by_test_id("my-codes")).to_contain_text("Calm", timeout=CYCLE_MS)
    saved(alex)
    # Codings live in each coder's file and are never touched by delete or restore.
    assert {a: my_codings(alex, a), b: my_codings(alex, b)} == before


def test_merged_codes_count_as_their_target_until_unmerged(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Happy")
    add_node(page, "code", "Joy")
    unit(page, "r2").click()
    code(page, "Happy").click()
    unit(page, "r3").click()
    code(page, "Joy").click()
    filter_by_code(page, "Joy", "me")
    assert shown_units(page) == ["r3"]

    node_action(page, "Happy", "Merge into…", mouse=True)
    page.get_by_label("Merge into").select_option(label="Joy")
    expect(page.get_by_role("dialog")).to_contain_text("This code has 1 coding across all coders")
    page.get_by_role("button", name="Merge", exact=True).click()
    expect(node(page, "Happy")).to_have_count(0)
    expect(node(page, "Joy").get_by_test_id("count")).to_have_text("2")
    expect(page.get_by_test_id("unit")).to_have_count(2)
    expect(unit(page, "r2").get_by_test_id("my-codes")).to_contain_text("Joy")

    trash = page.get_by_test_id("trash")
    trash.get_by_text("Deleted / merged").click()
    expect(trash).to_contain_text("Happy → Joy")
    trash.get_by_role("button", name="Unmerge").focus()
    page.keyboard.press("Enter")
    expect(node(page, "Joy").get_by_test_id("count")).to_have_text("1")
    expect(page.get_by_test_id("unit")).to_have_count(1)
    page.get_by_role("button", name="Remove filter").click()
    expect(unit(page, "r2").get_by_test_id("my-codes")).to_contain_text("Happy")


def swatch(page: Page, name: str):
    return node(page, name).locator("span[aria-hidden=true]").first


def test_editing_a_node_keeps_a_teammates_concurrent_edit(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    start(alex, app_url)
    add_node(alex, "code", "Joy")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Joy")).to_be_visible(timeout=CYCLE_MS)
    node_action(alex, "Joy", "Edit…")
    alex.get_by_label("Name", exact=True).fill("Delight")
    # Meanwhile Bo recolors the code.
    node_action(bo, "Joy", "Edit…")
    bo.get_by_role("button", name="Color #c01c28").click()
    bo.get_by_role("button", name="Save").click()
    saved(bo)
    red = "rgb(192, 28, 40)"
    expect(swatch(alex, "Joy")).to_have_css("background-color", red, timeout=CYCLE_MS)
    # Bo's change arriving neither resets Alex's form nor is undone by saving it.
    expect(alex.get_by_label("Name", exact=True)).to_have_value("Delight")
    alex.get_by_role("button", name="Save").click()
    expect(swatch(alex, "Delight")).to_have_css("background-color", red)
    expect(swatch(bo, "Delight")).to_have_css("background-color", red, timeout=10_000)


def test_two_coders_adding_codes_to_one_group_both_keep_them(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    start(alex, app_url)
    add_node(alex, "group", "Affect")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Affect")).to_be_visible(timeout=CYCLE_MS)
    add_node(alex, "code", "From Alex", inside="Affect")
    add_node(bo, "code", "From Bo", inside="Affect")
    for page in (alex, bo):
        expect(node(page, "From Alex")).to_have_attribute("aria-level", "2", timeout=10_000)
        expect(node(page, "From Bo")).to_have_attribute("aria-level", "2", timeout=10_000)


# --- SPEC §6 ------------------------------------------------------------------


def group_headings(page: Page) -> list[str]:
    return page.get_by_test_id("group").all_inner_texts()


def test_the_setup_groups_and_orders_the_units(page: Page, app_url: str) -> None:
    start(page, app_url)
    # Every answer to one question, then the next question.
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("question")
        editor.get_by_label("Page size").fill("500")
    choose_layout(page, "list")
    assert group_headings(page) == [f"question: Q{q}" for q in range(1, 7)]
    first = shown_units(page)[:40]
    assert {ROWS[int(u[1:]) - 2]["question"] for u in first} == {"Q1"}
    # Everything from one participant, then the next ("P2" before "P10"), in time order.
    # P2's rows are not in time order in the fixture (days 18, 21, 24, 27, 2, 5), so sorting
    # really reorders them.
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("participant")
        editor.get_by_label("Order").select_option("sorted")
        editor.get_by_label("Sort field 1").select_option("timestamp")
    headings = group_headings(page)
    assert headings[:3] == ["participant: P1", "participant: P2", "participant: P3"]
    assert headings.index("participant: P9") < headings.index("participant: P10")
    p2 = [ROWS[int(u[1:]) - 2] for u in shown_units(page)[6:12]]
    assert {r["participant"] for r in p2} == {"P2"}
    stamps = [r["timestamp"] for r in p2]
    source = [r["timestamp"] for r in ROWS if r["participant"] == "P2"]
    assert stamps == sorted(source) != source


def test_the_setup_counts_for_everyone_and_says_who_changed_it(
    context: BrowserContext, app_url: str
) -> None:
    alex, bo = context.new_page(), context.new_page()
    start(alex, app_url)
    saved(alex)
    before = read_file(alex, "project.json")
    join_as(bo, app_url, "Bo")
    expect(bo.get_by_test_id("stepper")).to_have_count(1)
    with changed_setup(alex) as editor:
        editor.get_by_label("Group by", exact=True).select_option("question")
        editor.get_by_label("Order").select_option("shuffled")
        # Out of the table, but still shown one at a time.
        editor.get_by_test_id("shown-field").first.get_by_label("in tables").uncheck()
    expect(bo.get_by_test_id("stepper")).to_have_count(2, timeout=10_000)
    shuffled = shown_units(alex)[:8]
    assert shuffled != [f"r{i}" for i in range(2, 50, 6)], "really shuffled"
    assert shown_units(bo)[:8] == shuffled
    reopen_as(alex, "responses", "Alex")
    assert shown_units(alex)[:8] == shuffled
    assert read_file(alex, "project.json") == before, "the file is as it was made"
    hidden = next(iter(ROWS[0]))
    expect(bo.get_by_role("columnheader", name=hidden, exact=True)).to_have_count(0)
    choose_layout(bo, "focus")
    expect(bo.get_by_test_id("unit").get_by_text(hidden, exact=True)).to_be_visible()
    bo.get_by_role("button", name="Project info").click()
    expect(bo.get_by_test_id("setup")).to_contain_text("Group by: question")
    expect(bo.get_by_text("Last changed by Alex, ")).to_be_visible()


def test_a_setup_that_cannot_be_is_refused_with_the_reason(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_role("button", name="Project info").click()
    page.get_by_role("button", name="Change…").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Page size").fill("5")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor.get_by_role("alert")).to_contain_text("page size")
    editor.get_by_label("Page size").fill("20")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor).to_have_count(0)


def test_an_unknown_renderer_is_shown_as_text_with_a_marker(page: Page, app_url: str) -> None:
    start(page, app_url)
    project = json.loads(read_file(page, "project.json"))["project"]
    setup = {
        "group_by": [],
        "order": {"kind": "source"},
        "show": [{"field": "response", "renderer": "sparkle", "options": {}, "table": True}],
        "codes": None,
        "layout": "list",
        "page_size": 10,
    }
    zed = {
        "format": "annotation-station/coder",
        "version": 2,
        "project": project,
        "coder": "zed-0001",
        "name": {"t": 1, "v": "Zed"},
        "setup": {"t": 1, "v": setup},
    }
    write_file(page, "coders/zed-0001.json", json.dumps(zed))
    sync_now(page)
    expect(page.get_by_test_id("unknown-renderer").first).to_contain_text(
        'Unknown renderer "sparkle"'
    )
    expect(unit(page, "r2")).to_contain_text(ROWS[0]["response"])
