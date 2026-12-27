"""Compare and consensus: the acceptance criteria of SPEC §7 (milestone M6), except
summaries (M7) and exports (M8)."""

import csv
import re

import pytest
from playwright.sync_api import Page, expect

from helpers import (
    FIXTURES,
    add_node,
    changed_setup,
    choose_layout,
    code,
    coder_called,
    coder_file,
    coder_files,
    create_project,
    data_file,
    filter_by_code,
    filter_menu,
    join_as,
    node,
    node_action,
    read_file,
    saved,
    shown_units,
    switch_to,
    texts,
)

ROWS = list(csv.DictReader((FIXTURES / "responses.csv").open()))


def apply(page: Page, name: str, *units: str) -> None:
    """Codes units through the table's checkboxes."""
    for u in units:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    code(page, name).click()
    page.get_by_role("button", name="Clear selection").click()


@pytest.fixture
def team(page: Page, app_url: str) -> tuple[Page, str, str]:
    """What Alex sees after Alex and then Bo coded, and the ids of the two. Both coded r2 and
    r5 with Joy; they differ on r3; only Alex coded r4."""
    a = create_project(page, app_url, "Alex", fixture="responses.csv", units=len(ROWS))
    add_node(page, "code", "Joy")
    add_node(page, "code", "Fear")
    apply(page, "Joy", "r2", "r3", "r4", "r5")
    join_as(page, "Bo")
    apply(page, "Joy", "r2", "r5")
    apply(page, "Fear", "r3")
    b = coder_called(page, "Bo")
    switch_to(page, "Alex")
    return page, a, b


def compare(page: Page, units: str | None = None, show: str | None = None) -> None:
    """Opens Compare if it is closed, and sets its choices."""
    button = page.get_by_role("button", name="Compare", exact=True)
    if button.get_attribute("aria-pressed") == "false":
        button.click()
    if units:
        page.get_by_label("Units", exact=True).select_option(units)
    if show:
        page.get_by_label("Show", exact=True).select_option(show)


def rows(page: Page) -> list[str]:
    return page.get_by_test_id("compare-row").evaluate_all("els => els.map(e => e.dataset.unit)")


def row(page: Page, unit: str):
    return page.locator(f"[data-testid=compare-row][data-unit='{unit}']")


def consensus(page: Page, unit: str) -> list[str]:
    return texts(row(page, unit).get_by_test_id("consensus").get_by_test_id("chip"))


def count(page: Page, text: str) -> None:
    expect(page.get_by_test_id("compare-count")).to_have_text(text)


def test_compare_shows_everyone_and_marks_differences(team) -> None:
    page, a, b = team
    compare(page)
    expect(page.get_by_test_id("coder-column")).to_have_text(["Alex (you)", "Bo"])
    count(page, "240 of 240 units")
    assert len(rows(page)) == 50
    expect(page.get_by_test_id("pager")).to_contain_text("Page 1 of 5")
    for coder, name in [(a, "Joy"), (b, "Fear")]:
        cell = row(page, "r3").locator(f"[data-testid=coding][data-coder='{coder}']")
        expect(cell.get_by_test_id("chip")).to_have_text([name])
    expect(row(page, "r3")).to_contain_text("Differs")
    expect(row(page, "r2")).not_to_contain_text("Differs")
    expect(row(page, "r4")).not_to_contain_text("Differs")  # only one coder
    expect(row(page, "r2")).to_contain_text(next(iter(ROWS[0].values())))

    compare(page, show="disagreements")
    count(page, "1 of 240 units")
    assert rows(page) == ["r3"]
    compare(page, show="unresolved")
    count(page, "240 of 240 units")


def test_compare_scopes(team) -> None:
    page, _, _ = team
    for u in ["r3", "r6"]:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    compare(page, units="units")
    count(page, "2 of 2 units")
    assert rows(page) == ["r3", "r6"]
    # The units shown, narrowed by the search box like the workspace.
    word = next(iter(ROWS[7].values()))
    page.get_by_label("Search").fill(word)
    expect(page.get_by_test_id("match-count")).to_be_visible()
    matches = int(page.get_by_test_id("match-count").inner_text().split()[0])
    assert 0 < matches < 240
    compare(page, units="view")
    count(page, f"{matches} of {matches} units")
    # Leaving Compare returns to the same workspace, selection included.
    page.get_by_role("button", name="Compare", exact=True).click()
    expect(page.get_by_test_id("selected")).to_have_text("2 selected")


def test_consensus_never_changes_a_coding(team) -> None:
    page, a, b = team
    before = [coder_file(page, c)["units"] for c in (a, b)]
    compare(page)
    row(page, "r3").get_by_role("button", name="Use Bo's").click()
    assert consensus(page, "r3") == ["Fear"]
    set_by = row(page, "r3").get_by_test_id("consensus-by")
    expect(set_by).to_contain_text("Set by Alex, ")
    # Edit it directly: the picker adds Joy and removes Fear.
    row(page, "r3").get_by_role("button", name="Edit the consensus").click()
    expect(page.get_by_label("Find a code")).to_be_focused()
    page.keyboard.type("joy")
    page.keyboard.press("Enter")
    page.get_by_label("Find a code").fill("fear")
    expect(page.get_by_role("option").get_by_label("all")).to_have_text("✓")
    page.keyboard.press("Enter")
    expect(page.get_by_role("option").get_by_label("none")).to_have_count(1)
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    assert consensus(page, "r3") == ["Joy"]
    row(page, "r4").get_by_role("button", name="Use Alex's").click()

    # Bo sees it, changes one and clears the other.
    switch_to(page, "Bo")
    compare(page)
    expect(set_by).to_contain_text("Set by Alex, ")
    row(page, "r3").get_by_role("button", name="Use Bo's").click()
    expect(set_by).to_contain_text("Set by Bo, ")
    row(page, "r4").get_by_role("button", name="Clear the consensus").click()
    assert consensus(page, "r4") == []

    switch_to(page, "Alex")
    compare(page)
    expect(set_by).to_contain_text("Set by Bo, ")
    assert consensus(page, "r3") == ["Fear"]
    assert consensus(page, "r4") == []
    assert [coder_file(page, c)["units"] for c in (a, b)] == before


def test_agreeing_that_nothing_applies(team) -> None:
    page, a, _ = team
    for name in ["Alex", "Bo"]:
        switch_to(page, name)
        page.get_by_label("Select unit r7", exact=True).click()
        page.keyboard.press("0")
        expect(page.get_by_test_id("nothing").get_by_test_id("count")).to_have_text("1")
    compare(page)
    agreed = row(page, "r7").get_by_test_id("consensus")
    said = row(page, "r7").get_by_test_id("coding")
    expect(said.get_by_test_id("nothing-applies")).to_have_count(2)
    expect(page.get_by_role("button", name="Accept unanimous")).to_have_text("Accept unanimous (3)")
    row(page, "r7").get_by_role("button", name="Use Alex's").click()
    expect(agreed.get_by_test_id("nothing-applies")).to_be_visible()

    # In the picker it is the first entry, for as long as there are no codes.
    row(page, "r7").get_by_role("button", name="Edit the consensus").click()
    option = page.get_by_role("option", name="Nothing applies")
    expect(option.get_by_label("all")).to_have_text("✓")
    page.keyboard.press("Enter")  # Joy, the first code
    expect(option).to_have_attribute("aria-disabled", "true")
    expect(agreed.get_by_test_id("chip")).to_have_text(["Joy"])
    page.keyboard.press("Enter")
    expect(agreed.get_by_test_id("nothing-applies")).to_have_count(0)
    expect(agreed.get_by_test_id("consensus-by")).to_have_count(0)
    page.keyboard.press("ArrowUp")
    page.keyboard.press("Enter")
    expect(agreed.get_by_test_id("nothing-applies")).to_be_visible()
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    row(page, "r7").get_by_role("button", name="Clear the consensus").click()
    expect(agreed.get_by_test_id("consensus-by")).to_have_count(0)


def test_accept_unanimous_reports_and_sets_exactly_its_units(team) -> None:
    page, a, b = team
    before = [coder_file(page, c)["units"] for c in (a, b)]
    compare(page)
    # r5 is unanimous (Joy), but the team had settled on Fear.
    row(page, "r5").get_by_role("button", name="Edit the consensus").click()
    expect(page.get_by_label("Find a code")).to_be_focused()
    page.keyboard.type("fear")
    page.keyboard.press("Enter")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    accept = page.get_by_role("button", name="Accept unanimous")
    expect(accept).to_have_text("Accept unanimous (2)")
    accept.click()
    dialog = page.get_by_role("dialog")
    expect(dialog).to_contain_text("sets the consensus of 2 units")
    expect(dialog.get_by_test_id("replacing")).to_contain_text("1 unit of them already has")
    dialog.get_by_role("button", name="Cancel").click()
    expect(dialog).to_have_count(0)
    assert consensus(page, "r5") == ["Fear"], "cancelling changes nothing"
    accept.click()
    dialog.get_by_role("button", name="Accept", exact=True).click()
    expect(page.get_by_test_id("accepted")).to_have_text("Consensus set for 2 units.")
    expect(accept).to_have_text("Accept unanimous (0)")
    expect(accept).to_be_disabled()
    saved(page)
    doc = coder_file(page, a)
    joy = doc["units"]["r2"]["codes"]["v"]
    agreed = doc["codebooks"]["b_0000000000"]["consensus"]
    assert {u: r["v"] for u, r in agreed.items()} == {"r2": joy, "r5": joy}
    assert [coder_file(page, c)["units"] for c in (a, b)] == before


def test_resolving_by_keyboard_moves_on_to_the_next_row(team) -> None:
    page, _, _ = team
    compare(page, show="unresolved")
    assert rows(page)[:4] == ["r2", "r3", "r4", "r5"]
    row(page, "r3").get_by_role("button", name="Use Bo's").focus()
    page.keyboard.press("Enter")
    count(page, "239 of 240 units")
    assert rows(page)[:3] == ["r2", "r4", "r5"]
    expect(row(page, "r4").get_by_role("button", name="Use Alex's")).to_be_focused()


def test_consensus_appears_in_units_and_filters(team) -> None:
    page, _, _ = team
    compare(page)
    row(page, "r3").get_by_role("button", name="Use Bo's").click()
    page.get_by_role("button", name="Compare", exact=True).click()
    shown = page.locator("[data-testid=unit][data-unit=r3]").get_by_test_id("consensus")
    expect(shown).to_have_text("Fear")
    expect(shown.locator("[title]")).to_have_attribute("title", re.compile("^Set by Alex, "))

    choose_layout(page, "list")
    filter_by_code(page, "Fear", "the consensus")
    assert shown_units(page) == ["r3"]
    # The codebook's consensus column shows it for the unit one is on.
    page.locator("[data-testid=unit][data-unit=r3]").click()
    expect(
        node(page, "Fear").locator("[data-testid=side-cell][data-coder=consensus] [role=img]")
    ).to_be_visible()
    page.get_by_role("button", name="Remove filter").click()
    with filter_menu(page) as menu:
        menu.get_by_role("button", name="No consensus").click()
    assert shown_units(page)[:3] == ["r2", "r4", "r5"]


RECORD_WRITES = """() => {
  window.__touched = [];
  for (const [type, method] of [["FileSystemFileHandle", "createWritable"],
      ["FileSystemDirectoryHandle", "removeEntry"], ["FileSystemHandle", "remove"],
      ["FileSystemFileHandle", "move"]]) {
    const original = window[type]?.prototype[method];
    if (!original) continue;
    window[type].prototype[method] = function (...args) {
      window.__touched.push(method === "createWritable" ? this.name : `${method} ${this.name}`);
      return original.apply(this, args);
    };
  }
}"""


def test_the_app_touches_no_file_but_the_current_coders(team) -> None:
    """SPEC §3.6, watched where the browser hands out file access, over an action of every
    kind: coding, the codebook, the setup, consensus, deleting what a teammate made."""
    page, a, b = team
    switch_to(page, "Bo")
    page.evaluate(RECORD_WRITES)
    others = {f: read_file(page, f) for f in ["project.json", data_file(page), f"coders/{a}.json"]}
    apply(page, "Joy", "r7")
    add_node(page, "group", "Feelings")
    node_action(page, "Joy", "Delete…")
    page.get_by_role("button", name="Delete", exact=True).click()
    expect(node(page, "Joy")).to_have_count(0)
    with changed_setup(page) as editor:
        editor.get_by_label("Page size").fill("20")
    compare(page)
    row(page, "r3").get_by_role("button", name="Use Bo's").click()
    expect(row(page, "r3").get_by_test_id("consensus-by")).to_contain_text("Set by Bo")
    saved(page)
    assert set(page.evaluate("window.__touched")) == {f"{b}.json"}
    assert {f: read_file(page, f) for f in others} == others
    assert sorted(coder_files(page)) == sorted([f"{a}.json", f"{b}.json"])
