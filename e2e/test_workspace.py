"""The workspace: the acceptance criteria of SPEC §4, §5 and §6, except
those about code renderers (test_renderers.py)."""

import csv
import json
import re

from playwright.sync_api import Page, expect

from helpers import (
    FIXTURES,
    add_node,
    bring_in,
    changed_setup,
    choose_coder,
    choose_layout,
    code,
    coder_called,
    coder_file,
    create_project,
    filter_by_code,
    filter_menu,
    fixture_files,
    join_as,
    my_codings,
    node,
    node_action,
    open_picker,
    read_file,
    reopen_as,
    saved,
    shown_units,
    switch_to,
    texts,
    write_file,
    zipped,
)

ROWS = list(csv.DictReader((FIXTURES / "responses.csv").read_text().splitlines()))


def start(page: Page, app_url: str, name: str = "Alex") -> str:
    return create_project(page, app_url, name, fixture="responses.csv", units=len(ROWS))


def unit(page: Page, unit_id: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit_id}']")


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
    assert regs["flag"]["v"] is True
    assert regs["codes"]["v"] is None  # not coded, which is not that nothing applies


def test_the_key_after_closing_a_dialog_is_for_the_screen(page: Page, app_url: str) -> None:
    create_project(page, app_url, layout="focus")
    open_picker(page)
    # Whoever codes a lot types on. A dialog that fades out would keep the focus meanwhile.
    fading = page.evaluate("""async () => {
      const picker = document.querySelector("[role=dialog]");
      const escape = { key: "Escape", bubbles: true, cancelable: true };
      document.activeElement.dispatchEvent(new KeyboardEvent("keydown", escape));
      await new Promise(requestAnimationFrame);
      return picker.getAnimations().length;
    }""")
    assert fading == 0
    expect(page.locator("[role=dialog]")).to_have_count(0)
    page.keyboard.press("n")
    expect(page.get_by_label("Write a comment")).to_be_focused()


def test_keys_in_an_open_menu_are_not_for_the_units(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Joy")
    unit(page, "r3").click(position={"x": 60, "y": 5})
    here = page.get_by_test_id("here")
    expect(here).to_have_text("r3")
    page.get_by_role("button", name="Actions for Joy").focus()
    page.keyboard.press("Enter")
    opened = page.locator("[role=menu][data-state=open]")
    expect(opened.locator("[role=menuitem]:focus")).to_have_count(1)
    for key in ["ArrowDown", "ArrowDown", "ArrowUp", "x", "f", "0", "u"]:
        page.keyboard.press(key)
    expect(opened).to_have_count(1)
    page.keyboard.press("Escape")
    expect(opened).to_have_count(0)
    expect(here).to_have_text("r3")
    expect(page.get_by_test_id("coded")).to_have_text("0 coded")
    expect(page.get_by_role("button", name="Clear selection")).to_have_count(0)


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
    # Ticking a unit with the mouse leaves the keys working.
    page.get_by_label("Select unit r5", exact=True).click()
    page.keyboard.press("ArrowDown")
    page.keyboard.press("x")
    expect(page.get_by_test_id("selected")).to_have_text("3 selected")
    page.get_by_label("Select unit r5", exact=True).click()
    page.keyboard.press("x")
    expect(page.get_by_test_id("selected")).to_have_text("3 selected")
    page.keyboard.press("x")
    page.get_by_label("Select unit r6", exact=True).click()
    expect(page.get_by_test_id("selected")).to_have_text("1 selected")
    # Keys typed into a text field stay there.
    page.keyboard.press("/")
    page.keyboard.type("xj")
    expect(page.get_by_label("Search")).to_have_value("xj")
    expect(page.get_by_test_id("selected")).to_have_text("1 selected")


def test_the_page_stays_still_while_it_saves(page: Page, app_url: str) -> None:
    """Whatever the save status says, the top bar must not wrap differently."""
    start(page, app_url)
    page.evaluate("""() => {
      const status = document.querySelector("[data-testid=save-status]");
      window.__seen = {};
      const note = () => {
        window.__seen[status.textContent.trim()] = status.getBoundingClientRect().width;
      };
      note();
      new MutationObserver(note).observe(status, {
        characterData: true, childList: true, subtree: true });
    }""")
    add_node(page, "code", "Joy")
    saved(page)
    widths = page.evaluate("window.__seen")
    assert {"Saved", "Saving…"} <= widths.keys()
    assert len(set(widths.values())) == 1, widths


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
        menu.get_by_role("button", name="Not coded").click()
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


def test_saying_that_nothing_applies(page: Page, app_url: str) -> None:
    me = start(page, app_url)
    add_node(page, "code", "Joy")
    row = page.get_by_test_id("nothing")
    mine = unit(page, "r2").get_by_test_id("my-codes")
    page.keyboard.press("0")
    expect(page.get_by_test_id("command-error")).to_contain_text("Choose a unit first")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("0")
    expect(mine).to_have_text("Nothing applies")
    expect(row).to_have_attribute("data-mine", "all")
    expect(row.get_by_test_id("count")).to_have_text("1")
    saved(page)
    assert my_codings(page, me)["r2"]["v"] == []
    # It counts as coded; saying it again takes it back.
    page.keyboard.press("u")
    expect(unit(page, "r3")).to_have_class(re.compile("bg-accent"))
    page.keyboard.press("ArrowUp")
    page.keyboard.press("0")
    expect(mine).to_have_text("")
    saved(page)
    assert my_codings(page, me)["r2"]["v"] is None

    # In the picker it is above the codes, which come first. A code takes its place.
    open_picker(page)
    page.keyboard.press("ArrowUp")
    page.keyboard.press("Enter")
    expect(mine).to_have_text("Nothing applies")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Enter")
    expect(mine).to_have_text("Joy")
    option = page.get_by_role("option", name="Nothing applies")
    expect(option).to_have_attribute("aria-disabled", "true")
    option.click(force=True)
    page.keyboard.press("Escape")
    expect(mine).to_have_text("Joy")
    page.keyboard.press("0")
    expect(page.get_by_test_id("command-error")).to_contain_text("take them off first")

    # Of a selection, it is said of the units without codes, and taken back from all of them.
    page.get_by_label("Select unit r2", exact=True).click()
    page.get_by_label("Select unit r4", exact=True).click(modifiers=["Shift"])
    button = row.get_by_role("button")
    button.click()
    expect(button).to_have_attribute("aria-label", "Nothing applies (on some)")
    for unit_id, codes in [("r2", "Joy"), ("r3", "Nothing applies"), ("r4", "Nothing applies")]:
        expect(unit(page, unit_id).get_by_test_id("my-codes")).to_have_text(codes)
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="Nothing applies").click()
        expect(menu.get_by_test_id("filter-count")).to_have_text("2 of 240 units shown")
    expect(page.get_by_test_id("filter-chip")).to_have_text(
        re.compile("^nothing applies, says Alex")
    )
    button.click()
    expect(row.get_by_test_id("count")).to_have_text("0")
    expect(node(page, "Joy").get_by_test_id("count")).to_have_text("1")


def test_shift_click_selects_a_range(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_label("Select unit r3", exact=True).click()
    page.get_by_label("Select unit r7", exact=True).click(modifiers=["Shift"])
    expect(page.get_by_test_id("selected")).to_have_text("5 selected")


def test_other_coders_codes_are_beside_mine(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Joy")
    join_as(page, "Bo")
    unit(page, "r2").click()
    code(page, "Joy").click()
    switch_to(page, "Alex")
    others = unit(page, "r2").get_by_test_id("other-codes")
    expect(others).to_contain_text("Bo")
    expect(others).to_contain_text("Joy")
    # Counts per coder on hover.
    expect(node(page, "Joy").get_by_test_id("count")).to_have_attribute(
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
    assert stored == [
        {
            "position": 2,
            "layout": "focus",
            "groups": None,
            "sideBySide": None,
            "fullCode": False,
        }
    ]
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
    # Rename, describe and recolor (mouse), then check it by keyboard. Linux WebKit takes the
    # first press after a drag for a part of the drag, so that one goes elsewhere.
    page.get_by_test_id("project-name").click()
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
    page.get_by_label("Description").fill("Is worried.")
    page.keyboard.press("Control+Enter")
    expect(page.locator("[role=dialog]")).to_have_count(0)
    node_action(page, "Worry", "Edit…")
    expect(page.get_by_label("Description")).to_have_value("Is worried.")
    page.keyboard.press("Escape")
    # Two live nodes with one name are both marked.
    add_node(page, "code", "Calm")
    expect(page.get_by_test_id("node").filter(has_text="duplicate")).to_have_count(2)


def test_deleting_a_group_and_restoring_it_returns_everything(page: Page, app_url: str) -> None:
    a = start(page, app_url)
    add_node(page, "group", "Affect")
    add_node(page, "code", "Joy", inside="Affect")
    add_node(page, "code", "Calm", inside="Affect")
    for unit_id in ["r2", "r3", "r4"]:
        unit(page, unit_id).click()
        code(page, "Joy").click()
    join_as(page, "Bo")
    unit(page, "r5").click()
    code(page, "Calm").click()
    b = coder_called(page, "Bo")
    switch_to(page, "Alex")
    before = {a: my_codings(page, a), b: my_codings(page, b)}
    shape = tree(page)

    node_action(page, "Affect", "Delete…")
    confirm = page.get_by_role("dialog")
    expect(confirm).to_contain_text("the 2 codes beneath it")
    expect(confirm).to_contain_text("hides 4 codings across all coders")
    page.get_by_role("button", name="Delete", exact=True).click()
    expect(node(page, "Joy")).to_have_count(0)
    expect(unit(page, "r2").get_by_test_id("my-codes")).not_to_contain_text("Joy")
    expect(unit(page, "r5")).not_to_contain_text("Calm")

    trash = page.get_by_test_id("trash")
    trash.get_by_text("Deleted / merged").click()
    expect(trash).to_contain_text("deleted by Alex")
    trash.get_by_role("button", name="Restore").click()
    assert tree(page) == shape
    expect(unit(page, "r2").get_by_test_id("my-codes")).to_contain_text("Joy")
    expect(unit(page, "r5").get_by_test_id("other-codes")).to_contain_text("Calm")
    saved(page)
    # Codings live in each coder's file and are never touched by delete or restore.
    assert {a: my_codings(page, a), b: my_codings(page, b)} == before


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
    dialog = page.get_by_role("dialog")
    expect(dialog).to_contain_text("This code has 1 coding across all coders")
    dialog.get_by_role("button", name="Merge", exact=True).click()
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


def test_merged_groups_are_one_until_unmerged(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "group", "Affect")
    add_node(page, "code", "Joy", inside="Affect")
    add_node(page, "group", "Mixed", inside="Affect")
    add_node(page, "code", "Both", inside="Mixed")
    add_node(page, "group", "Feelings")
    add_node(page, "code", "Calm", inside="Feelings")
    shape = tree(page)

    node_action(page, "Affect", "Merge into…")
    dialog = page.get_by_role("dialog")
    target = dialog.get_by_label("Merge into")
    # Groups only, and not the group itself.
    expect(target.locator("option")).to_have_text(
        ["Choose a group", re.compile("Mixed"), "Feelings"]
    )
    # One that is inside takes the place of the group.
    target.select_option(value=target.locator("option").nth(1).get_attribute("value"))
    expect(dialog).to_contain_text('"Mixed" is inside "Affect", and will take its place.')
    target.select_option(label="Feelings")
    expect(dialog).not_to_contain_text("take its place")
    dialog.get_by_role("button", name="Merge", exact=True).click()
    expect(node(page, "Affect")).to_have_count(0)
    assert names(page) == ["Feelings", "Calm", "Joy", "Mixed", "Both"]

    trash = page.get_by_test_id("trash")
    trash.get_by_text("Deleted / merged").click()
    expect(trash).to_contain_text("Affect → Feelings")
    trash.get_by_role("button", name="Unmerge").click()
    expect(node(page, "Affect")).to_have_count(1)
    assert tree(page) == shape


def test_a_code_can_be_renamed_and_recolored(page: Page, app_url: str) -> None:
    start(page, app_url)
    add_node(page, "code", "Joy")
    node_action(page, "Joy", "Edit…")
    page.get_by_label("Name", exact=True).fill("Delight")
    page.get_by_role("button", name="Color #c01c28").click()
    page.get_by_role("button", name="Save").click()
    swatch = node(page, "Delight").locator("span[aria-hidden=true]").first
    expect(swatch).to_have_css("background-color", "rgb(192, 28, 40)")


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


def test_the_setup_counts_for_everyone_and_says_who_changed_it(page: Page, app_url: str) -> None:
    start(page, app_url)
    before = read_file(page, "project.json")
    expect(page.get_by_test_id("stepper")).to_have_count(1)
    with changed_setup(page) as editor:
        editor.get_by_label("Group by", exact=True).select_option("question")
        editor.get_by_label("Order").select_option("shuffled")
        # Out of the table, but still shown one at a time.
        editor.get_by_test_id("shown-field").first.get_by_label("in tables").uncheck()
    shuffled = shown_units(page)[:8]
    assert shuffled != [f"r{i}" for i in range(2, 50, 6)], "really shuffled"
    reopen_as(page, "responses", "Alex")
    assert shown_units(page)[:8] == shuffled
    join_as(page, "Bo")
    expect(page.get_by_test_id("stepper")).to_have_count(2)
    assert shown_units(page)[:8] == shuffled
    assert read_file(page, "project.json") == before, "the file is as it was made"
    hidden = next(iter(ROWS[0]))
    expect(page.get_by_role("columnheader", name=hidden, exact=True)).to_have_count(0)
    choose_layout(page, "focus")
    expect(page.get_by_test_id("unit").get_by_text(hidden, exact=True)).to_be_visible()
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("setup")).to_contain_text("Group by: question")
    expect(page.get_by_text("Last changed by Alex, ")).to_be_visible()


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
    project = json.loads(read_file(page, "project.json"))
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
        "version": project["version"],
        "project": project["project"],
        "coder": "zed-0001",
        "name": {"t": 1, "v": "Zed"},
        "setup": {"t": 1, "v": setup},
    }
    write_file(page, "coders/zed-0001.json", json.dumps(zed))
    reopen_as(page, "responses", "Alex")
    expect(page.get_by_test_id("unknown-renderer").first).to_contain_text(
        'Unknown renderer "sparkle"'
    )
    expect(unit(page, "r2")).to_contain_text(ROWS[0]["response"])


def test_a_color_of_ones_own_is_taken_when_it_is_written(page: Page, app_url: str) -> None:
    me = start(page, app_url)

    def color_of(name: str) -> str | None:
        saved(page)
        nodes = coder_file(page, me)["codebooks"]["b_0000000000"]["nodes"].values()
        [found] = [n for n in nodes if n["name"]["v"] == name]
        return found.get("color", {}).get("v")

    # Nobody leaves the field before pressing Enter.
    page.get_by_role("button", name="+ Code").click()
    page.get_by_label("Name", exact=True).fill("Joy")
    other = page.get_by_label("Other color (#rrggbb)")
    other.fill("#1F77")
    expect(page.get_by_role("dialog")).to_contain_text("Write the color as #rrggbb")
    expect(page.get_by_role("button", name="Create")).to_be_disabled()
    other.press_sequentially("b4")
    other.press("Enter")
    expect(page.get_by_role("dialog")).to_have_count(0)
    assert color_of("Joy") == "#1f77b4"

    # At top level there is no group to inherit from: the next unused color it is.
    page.get_by_role("button", name="+ Code").click()
    page.get_by_label("Name", exact=True).fill("Fear")
    other.fill("#ff0000")
    plain = page.get_by_role("button", name="Next unused")
    expect(plain).to_have_attribute("aria-pressed", "false")
    plain.click()
    expect(plain).to_have_attribute("aria-pressed", "true")
    expect(other).to_have_value("")
    page.get_by_role("button", name="Create").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    assert color_of("Fear") not in (None, "#ff0000", "#1f77b4")

    # In a group it can be taken back, to have the group's color.
    add_node(page, "group", "Topics")
    add_node(page, "code", "Loops", inside="Topics")
    for choose, color in [("#00ff00", "#00ff00"), (None, None)]:
        node_action(page, "Loops", "Edit…")
        if choose:
            other.fill(choose)
        else:
            page.get_by_role("button", name="Inherit").click()
        page.get_by_role("button", name="Save").click()
        expect(page.get_by_role("dialog")).to_have_count(0)
        assert color_of("Loops") == color


def test_what_is_refused_in_a_dialog_is_said_in_it(page: Page, app_url: str) -> None:
    start(page, app_url)
    page.get_by_role("button", name="+ Code").click()
    dialog = page.get_by_role("dialog")
    name = page.get_by_label("Name", exact=True)
    name.evaluate(
        """(field) => {
          field.value = "two\\u0007bells";
          field.dispatchEvent(new InputEvent("input", { bubbles: true }));
        }"""
    )
    page.get_by_role("button", name="Create").click()
    # The dialog covers what the workspace says; it stays open to put it right.
    expect(dialog.get_by_test_id("refusal")).to_contain_text("control characters")
    name.fill("Bells")
    page.get_by_role("button", name="Create").click()
    expect(dialog).to_have_count(0)
    expect(node(page, "Bells")).to_be_visible()
    expect(page.get_by_test_id("command-error")).to_have_count(0)


def test_what_others_did_at_the_same_time_is_marked(page: Page, app_url: str) -> None:
    files = fixture_files()
    ana, bo = (json.loads(files[f"coders/{who}.json"]) for who in ["ana-0001", "bo-0002"])
    t = ana["name"]["t"]
    # Each moved one group into the other, and a code went into a group that nobody has.
    nodes = ana["codebooks"]["b_0000000000"]["nodes"]
    nodes["g_0000000001"]["parent"] = {"t": t + 1, "v": "g_0000000003"}
    nodes["c_0000000004"]["parent"] = {"t": t + 1, "v": "g_0000000099"}
    moved = {"g_0000000003": {"parent": {"t": t + 2, "v": "g_0000000001"}}}
    bo["codebooks"] = {"b_0000000000": {"nodes": moved}}
    files["coders/ana-0001.json"] = json.dumps(ana).encode()
    files["coders/bo-0002.json"] = json.dumps(bo).encode()
    bring_in(page, app_url, zipped("study.zip", files))
    choose_coder(page, "Ana")
    marks = page.get_by_test_id("node").get_by_text(re.compile("^(moved back|no group|unknown)$"))
    assert sorted(texts(marks)) == ["moved back", "no group", "unknown"]
    # Moving it anywhere clears it.
    node_action(page, "=1+1", "Move to…")
    page.get_by_label("Move into").select_option(label="Affect")
    page.get_by_role("button", name="Move", exact=True).click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(node(page, "=1+1")).not_to_contain_text("no group")
