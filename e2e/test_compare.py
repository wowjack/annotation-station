"""Compare and consensus: the acceptance criteria of SPEC §7 (milestone M6), except
summaries (M7) and exports (M8)."""

import csv
import re

import pytest
from playwright.sync_api import BrowserContext, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    choose_view,
    code,
    coder_file,
    coder_files,
    create_project,
    join_as,
    node,
    node_action,
    open_project,
    read_file,
    sync_now,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

ROWS = list(csv.DictReader((FIXTURES / "responses.csv").open()))
CYCLE_MS = 6_000  # one sync cycle and a second to redraw


def saved(page: Page) -> None:
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)


def apply(page: Page, name: str, *units: str) -> None:
    """Codes units through the table's checkboxes."""
    for u in units:
        page.get_by_label(f"Select unit {u}", exact=True).click()
    code(page, name).click()
    page.get_by_role("button", name="Clear selection").click()


@pytest.fixture
def team(context: BrowserContext, app_url: str) -> tuple[Page, Page, str, str]:
    """Alex and Bo on one folder. Both coded r2 and r5 with Joy; they differ on r3; only
    Alex coded r4. Alex's page shows Bo's work."""
    alex, bo = context.new_page(), context.new_page()
    a = create_project(alex, app_url, "Alex", fixture="responses.csv", units=len(ROWS))
    add_node(alex, "code", "Joy")
    add_node(alex, "code", "Fear")
    apply(alex, "Joy", "r2", "r3", "r4", "r5")
    saved(alex)
    join_as(bo, app_url, "Bo")
    expect(node(bo, "Fear")).to_be_visible(timeout=CYCLE_MS)
    apply(bo, "Joy", "r2", "r5")
    apply(bo, "Fear", "r3")
    saved(bo)
    sync_now(alex)
    expect(node(alex, "Fear").get_by_test_id("count")).to_have_attribute(
        "title", re.compile("Bo: 1"), timeout=CYCLE_MS
    )
    b = next(c for c in (n.removesuffix(".json") for n in coder_files(alex)) if c != a)
    return alex, bo, a, b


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
    return row(page, unit).get_by_test_id("consensus").get_by_test_id("chip").all_inner_texts()


def count(page: Page, text: str) -> None:
    expect(page.get_by_test_id("compare-count")).to_have_text(text)


def test_compare_shows_everyone_and_marks_differences(team) -> None:
    alex, _, a, b = team
    compare(alex)
    expect(alex.get_by_test_id("coder-column")).to_have_text(["Alex (you)", "Bo"])
    count(alex, "240 of 240 units")
    assert len(rows(alex)) == 50
    expect(alex.get_by_test_id("pager")).to_contain_text("Page 1 of 5")
    for coder, name in [(a, "Joy"), (b, "Fear")]:
        cell = row(alex, "r3").locator(f"[data-testid=coding][data-coder='{coder}']")
        expect(cell.get_by_test_id("chip")).to_have_text([name])
    expect(row(alex, "r3")).to_contain_text("Differs")
    expect(row(alex, "r2")).not_to_contain_text("Differs")
    expect(row(alex, "r4")).not_to_contain_text("Differs")  # only one coder
    expect(row(alex, "r2")).to_contain_text(next(iter(ROWS[0].values())))

    compare(alex, show="disagreements")
    count(alex, "1 of 240 units")
    assert rows(alex) == ["r3"]
    compare(alex, show="unresolved")
    count(alex, "240 of 240 units")


def test_compare_scopes(team) -> None:
    alex, _, _, _ = team
    for u in ["r3", "r6"]:
        alex.get_by_label(f"Select unit {u}", exact=True).click()
    compare(alex, units="units")
    count(alex, "2 of 2 units")
    assert rows(alex) == ["r3", "r6"]
    # The current view, narrowed by the search box like the workspace.
    word = next(iter(ROWS[7].values()))
    alex.get_by_label("Search").fill(word)
    expect(alex.get_by_test_id("match-count")).to_be_visible()
    matches = int(alex.get_by_test_id("match-count").inner_text().split()[0])
    assert 0 < matches < 240
    compare(alex, units="view")
    count(alex, f"{matches} of {matches} units")
    # Leaving Compare returns to the same workspace, selection included.
    alex.get_by_role("button", name="Compare", exact=True).click()
    expect(alex.get_by_test_id("selected")).to_have_text("2 selected")


def test_consensus_never_changes_a_coding(team) -> None:
    alex, bo, a, b = team
    before = [coder_file(alex, c)["units"] for c in (a, b)]
    compare(alex)
    row(alex, "r3").get_by_role("button", name="Use Bo's").click()
    assert consensus(alex, "r3") == ["Fear"]
    expect(row(alex, "r3").get_by_test_id("consensus-by")).to_contain_text("Set by Alex, ")
    # Edit it directly: the picker adds Joy and removes Fear.
    row(alex, "r3").get_by_role("button", name="Edit the consensus").click()
    expect(alex.get_by_label("Find a code")).to_be_focused()
    alex.keyboard.type("joy")
    alex.keyboard.press("Enter")
    alex.get_by_label("Find a code").fill("fear")
    expect(alex.get_by_role("option").get_by_label("all")).to_have_text("✓")
    alex.keyboard.press("Enter")
    expect(alex.get_by_role("option").get_by_label("none")).to_have_count(1)
    alex.keyboard.press("Escape")
    expect(alex.get_by_role("dialog")).to_have_count(0)
    assert consensus(alex, "r3") == ["Joy"]
    row(alex, "r4").get_by_role("button", name="Use Alex's").click()
    saved(alex)

    # Bo sees it, changes one and clears the other.
    compare(bo)
    expect(row(bo, "r3").get_by_test_id("consensus-by")).to_contain_text(
        "Set by Alex, ", timeout=CYCLE_MS
    )
    row(bo, "r3").get_by_role("button", name="Use Bo's").click()
    expect(row(bo, "r3").get_by_test_id("consensus-by")).to_contain_text("Set by Bo, ")
    row(bo, "r4").get_by_role("button", name="Clear the consensus").click()
    assert consensus(bo, "r4") == []
    saved(bo)
    expect(row(alex, "r3").get_by_test_id("consensus-by")).to_contain_text(
        "Set by Bo, ", timeout=CYCLE_MS
    )
    assert consensus(alex, "r3") == ["Fear"]
    assert consensus(alex, "r4") == []
    assert [coder_file(alex, c)["units"] for c in (a, b)] == before


def test_accept_unanimous_reports_and_sets_exactly_its_units(team) -> None:
    alex, _, a, b = team
    before = [coder_file(alex, c)["units"] for c in (a, b)]
    compare(alex)
    # r5 is unanimous (Joy), but the team had settled on Fear.
    row(alex, "r5").get_by_role("button", name="Edit the consensus").click()
    expect(alex.get_by_label("Find a code")).to_be_focused()
    alex.keyboard.type("fear")
    alex.keyboard.press("Enter")
    alex.keyboard.press("Escape")
    expect(alex.get_by_role("dialog")).to_have_count(0)
    accept = alex.get_by_role("button", name="Accept unanimous")
    expect(accept).to_have_text("Accept unanimous (2)")
    accept.click()
    dialog = alex.get_by_role("dialog")
    expect(dialog).to_contain_text("sets the consensus of 2 units")
    expect(dialog.get_by_test_id("replacing")).to_contain_text("1 unit of them already has")
    dialog.get_by_role("button", name="Cancel").click()
    expect(dialog).to_have_count(0)
    assert consensus(alex, "r5") == ["Fear"], "cancelling changes nothing"
    accept.click()
    dialog.get_by_role("button", name="Accept", exact=True).click()
    expect(alex.get_by_test_id("accepted")).to_have_text("Consensus set for 2 units.")
    expect(accept).to_have_text("Accept unanimous (0)")
    expect(accept).to_be_disabled()
    saved(alex)
    doc = coder_file(alex, a)
    joy = doc["units"]["r2"]["codes"]["v"]
    assert {u: r["v"] for u, r in doc["consensus"].items()} == {"r2": joy, "r5": joy}
    assert [coder_file(alex, c)["units"] for c in (a, b)] == before


def test_resolving_by_keyboard_moves_on_to_the_next_row(team) -> None:
    alex, _, _, _ = team
    compare(alex, show="unresolved")
    assert rows(alex)[:4] == ["r2", "r3", "r4", "r5"]
    row(alex, "r3").get_by_role("button", name="Use Bo's").focus()
    alex.keyboard.press("Enter")
    count(alex, "239 of 240 units")
    assert rows(alex)[:3] == ["r2", "r4", "r5"]
    expect(row(alex, "r4").get_by_role("button", name="Use Alex's")).to_be_focused()


def test_consensus_appears_in_units_and_filters(team) -> None:
    alex, _, _, _ = team
    compare(alex)
    row(alex, "r3").get_by_role("button", name="Use Bo's").click()
    alex.get_by_role("button", name="Compare", exact=True).click()
    shown = alex.locator("[data-testid=unit][data-unit=r3]").get_by_test_id("consensus")
    expect(shown).to_have_text("Fear")
    expect(shown.locator("[title]")).to_have_attribute("title", re.compile("^Set by Alex, "))

    def view(name: str, kind: str) -> list[str]:
        choose_view(alex, "All units")  # a new view starts from the one shown
        alex.get_by_role("button", name="New view").click()
        editor = alex.get_by_role("dialog")
        editor.get_by_label("Add a filter").select_option(kind)
        if kind == "has_code":
            editor.get_by_label("Code", exact=True).select_option(label="Fear")
            editor.get_by_label("By", exact=True).select_option("consensus")
        editor.get_by_label("Layout").select_option("list")
        editor.get_by_label("Name", exact=True).fill(name)
        editor.get_by_role("button", name="Save as new", exact=True).click()
        expect(editor).to_have_count(0)
        return alex.get_by_test_id("unit").evaluate_all("els => els.map(e => e.dataset.unit)")

    assert view("Agreed Fear", "has_code") == ["r3"]
    expect(alex.get_by_test_id("consensus-by")).to_contain_text("Set by Alex, ")
    assert view("Open", "no_consensus")[:3] == ["r2", "r4", "r5"]


RECORD_WRITES = """
window.__touched = [];
const { createWritable } = FileSystemFileHandle.prototype;
FileSystemFileHandle.prototype.createWritable = function (...args) {
  window.__touched.push(this.name);
  return createWritable.apply(this, args);
};
for (const [type, method] of [[FileSystemDirectoryHandle, "removeEntry"],
    [FileSystemHandle, "remove"], [FileSystemFileHandle, "move"]]) {
  const original = type.prototype[method];
  if (!original) continue;
  type.prototype[method] = function (...args) {
    window.__touched.push(`${method} ${this.name}`);
    return original.apply(this, args);
  };
}
"""


def test_the_app_touches_no_file_but_the_current_coders(
    context: BrowserContext, team, app_url: str
) -> None:
    """SPEC §3.6, watched where the browser hands out file access, over an action of every
    kind: coding, the codebook, views, consensus, deleting what a teammate made."""
    alex, bo, a, b = team
    bo.close()
    alex.close()
    page = context.new_page()
    page.add_init_script(RECORD_WRITES)
    open_project(page, app_url)
    page.get_by_label("Bo").check()
    page.get_by_role("button", name="Continue").click()
    others = {
        f: read_file(page, f) for f in ["project.json", "data/units.json", f"coders/{a}.json"]
    }
    apply(page, "Joy", "r7")
    add_node(page, "group", "Feelings")
    node_action(page, "Joy", "Delete…")
    page.get_by_role("button", name="Delete", exact=True).click()
    expect(node(page, "Joy")).to_have_count(0)
    page.get_by_role("button", name="Edit view").click()
    page.get_by_role("dialog").get_by_label("Layout").select_option("list")
    page.get_by_role("dialog").get_by_role("button", name="Save as new").click()
    compare(page)
    row(page, "r3").get_by_role("button", name="Use Bo's").click()
    expect(row(page, "r3").get_by_test_id("consensus-by")).to_contain_text("Set by Bo")
    saved(page)
    assert set(page.evaluate("window.__touched")) == {f"{b}.json"}
    assert {f: read_file(page, f) for f in others} == others
    assert sorted(coder_files(page)) == sorted([f"{a}.json", f"{b}.json"])
