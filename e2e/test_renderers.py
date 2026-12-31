"""The code renderers: `code` and `diff-prev` on the snapshot fixture, and
Shiki loaded only when a unit shows code (SPEC §6.4, web/ARCHITECTURE.md §8)."""

import csv
import re

from playwright.sync_api import Locator, Page, expect

from helpers import box, changed_setup, choose_layout, create_project, reopen_as, show_code

# Rows of e2e/fixtures/snapshots.csv are out of time order; grouped by student
# and sorted by timestamp they come as: S1 09:00, 09:10, 09:20; S2 10:00, 10:05; S3.
WALK = ["r5", "r7", "r3", "r6", "r2", "r4"]
FIRST_IN_GROUP = {"r5", "r6", "r4"}
EXPECTED = {
    "r7": [
        ("equal", "def area(w, h):"),
        ("insert", '    """Area of a rectangle."""'),
        ("equal", "    return w * h"),
        ("insert", ""),
        ("insert", "print(area(2, 3))"),
    ],
    "r3": [
        ("equal", "def area(w, h):"),
        ("equal", '    """Area of a rectangle."""'),
        ("insert", "    if w < 0 or h < 0:"),
        ("insert", '        raise ValueError("negative side")'),
        ("equal", "    return w * h"),
        ("delete", ""),
        ("delete", "print(area(2, 3))"),
    ],
    # r2 was saved with Windows line endings: "print(total)" still counts as unchanged.
    "r2": [
        ("delete", "total = 0"),
        ("delete", "for n in range(10):"),
        ("delete", "    total += n"),
        ("insert", "total = sum(range(10))"),
        ("equal", "print(total)"),
    ],
}


KEYWORD = "rgb(160, 17, 31)"  # in the theme github-light-high-contrast


def record_requests(page: Page) -> list[str]:
    """The URL of every request the page makes from now on."""
    urls: list[str] = []
    page.on("request", lambda r: urls.append(r.url))
    return urls


def shiki(urls: list[str]) -> list[str]:
    """File names of Shiki's chunks among them (named so by web/vite.config.ts)."""
    names = (u.rsplit("/", 1)[-1] for u in urls)
    return sorted(n for n in names if n.startswith("shiki-"))


def unit(page: Page, unit_id: str):
    return page.locator(f"[data-testid=unit][data-unit='{unit_id}']")


def diff_rows(page: Page, unit_id: str) -> list[tuple[str, str]]:
    rows = unit(page, unit_id).get_by_test_id("diff-line")
    return [
        (tag, text)
        for tag, text in rows.evaluate_all(
            "els => els.map(e => [e.dataset.tag,"
            " e.querySelector('[data-testid=diff-text]').textContent])"
        )
    ]


def test_diff_prev_shows_exactly_the_expected_changes(page: Page, app_url: str) -> None:
    requests = record_requests(page)
    create_project(page, app_url, fixture="snapshots.csv", units=6)
    show_code(page, "diff-prev", "python")
    assert page.get_by_test_id("unit").evaluate_all("els => els.map(e => e.dataset.unit)") == WALK
    for unit_id in FIRST_IN_GROUP:
        expect(unit(page, unit_id).get_by_test_id("code-note")).to_have_text(
            "First in its group: shown whole."
        )
        expect(unit(page, unit_id).get_by_test_id("diff")).to_have_count(0)
    for unit_id, expected in EXPECTED.items():
        expect(unit(page, unit_id).get_by_test_id("diff")).to_have_attribute("data-colored", "true")
        assert diff_rows(page, unit_id) == expected, unit_id
    expect(unit(page, "r3").get_by_test_id("diff-summary")).to_have_text(
        "2 added, 2 removed since the previous unit."
    )
    # Added and removed lines carry a mark, not only a color.
    marks = unit(page, "r3").get_by_test_id("diff-mark").all_inner_texts()
    assert [m.strip() for m in marks] == ["", "", "+", "+", "", "−", "−"]
    # Shiki came in pieces: its core, two themes and the one language used.
    assert [n.split("-")[1] for n in shiki(requests)] == ["github", "github", "python", "shiki"]


def test_the_full_code_can_be_shown_instead_of_the_changes(page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="snapshots.csv", units=6)
    show_code(page, "diff-prev", "python")
    diffs, codes = page.get_by_test_id("diff"), page.get_by_test_id("code")
    expect(diffs).to_have_count(len(EXPECTED))

    def choose(within: Locator, what: str) -> None:
        choice = within.get_by_role("group", name="What to show of code")
        choice.get_by_role("button", name=what).click()
        expect(choice.locator("[aria-pressed=true]")).to_have_text(what)

    # The choice on one unit is for all of them.
    choose(unit(page, "r3"), "Full code")
    expect(diffs).to_have_count(0)
    expect(codes).to_have_count(len(WALK))
    expect(unit(page, "r3").get_by_test_id("code").locator("tr")).to_have_count(5)
    expect(unit(page, "r3").get_by_test_id("code")).to_have_attribute("data-colored", "true")
    # It stays while one walks on, and `d` switches back and forth.
    choose_layout(page, "focus")
    expect(unit(page, "r3").get_by_test_id("code")).to_be_visible()
    page.get_by_test_id("position").click()  # out of the field: keys act on the units
    page.keyboard.press("ArrowLeft")
    expect(unit(page, "r7").get_by_test_id("code")).to_be_visible()
    page.keyboard.press("d")
    expect(unit(page, "r7").get_by_test_id("diff")).to_be_visible()
    page.keyboard.press("ArrowRight")
    expect(unit(page, "r3").get_by_test_id("diff")).to_be_visible()
    page.keyboard.press("d")
    expect(unit(page, "r3").get_by_test_id("code")).to_be_visible()
    # It is remembered in this browser, and is the same in the table and in Compare.
    reopen_as(page, "snapshots", "Alex")
    expect(codes).to_have_count(1)
    choose_layout(page, "table")
    expect(codes).to_have_count(len(WALK))
    choose(page.get_by_role("main"), "Changes")
    expect(diffs).to_have_count(len(EXPECTED))
    page.get_by_role("button", name="Compare").click()
    expect(diffs).to_have_count(len(EXPECTED))
    choose(page.get_by_test_id("compare"), "Full code")
    expect(codes).to_have_count(len(WALK))


def test_code_numbers_lines_and_colors_only_when_a_language_is_chosen(
    page: Page, app_url: str
) -> None:
    requests = record_requests(page)
    create_project(page, app_url, fixture="snapshots.csv", units=6)
    show_code(page, "code", "plain")
    block = unit(page, "r3").get_by_test_id("code")
    expect(block.locator("tr")).to_have_count(5)
    expect(block.locator("tr").nth(2)).to_have_text("3 if w < 0 or h < 0:")
    expect(block).to_have_attribute("data-colored", "false")
    assert shiki(requests) == [], "plain text needs no Shiki"
    show_code(page, "code", "python")
    block = unit(page, "r3").get_by_test_id("code")
    expect(block).to_have_attribute("data-colored", "true")
    expect(block.locator("span", has_text="raise")).to_have_css("color", KEYWORD)


def test_a_text_only_project_never_requests_shiki(page: Page, app_url: str) -> None:
    requests = record_requests(page)
    create_project(page, app_url)
    page.get_by_role("button", name="+ Code").click()
    page.get_by_label("Name", exact=True).fill("Joy")
    page.get_by_role("button", name="Create").click()
    page.get_by_test_id("unit").first.click()
    page.get_by_test_id("apply-code").click()
    # Choosing a code renderer in the editor lists languages without loading Shiki.
    page.get_by_role("button", name="Project info").click()
    page.get_by_role("button", name="Change…").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Renderer 1").select_option("code")
    expect(editor.get_by_label("Language")).to_be_visible()
    editor.get_by_role("button", name="Cancel").click()
    page.get_by_role("button", name="Project info").click()
    page.keyboard.press("/")
    page.keyboard.type("week")
    expect(page.get_by_test_id("match-count")).to_be_visible()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    assert any(u.endswith(".wasm") for u in requests), "the log sees the app's own files"
    assert shiki(requests) == []
    # Nor is Shiki bundled into a script that did load: none contains its error class.
    scripts = sorted({u for u in requests if u.endswith(".js")})
    assert scripts
    for url in scripts:
        source = page.evaluate("async (u) => (await fetch(u)).text()", url)
        assert "ShikiError" not in source, url


def test_a_value_too_large_to_compare_or_color_is_shown_whole(
    page: Page, app_url: str, tmp_path
) -> None:
    big = tmp_path / "big.csv"
    with big.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["student", "timestamp", "file", "code"])
        w.writerow(["S1", "1", "a.py", "x = 1\n"])
        w.writerow(["S1", "2", "a.py", "x = 2\n" * 50_001])  # over the diff's line limit
    create_project(page, app_url, fixture=str(big), units=2)
    show_code(page, "diff-prev", "python")
    note = unit(page, "r3").get_by_test_id("code-note")
    expect(note).to_contain_text("Not compared with the previous unit")
    expect(note).to_contain_text("more than 50000 lines")
    expect(unit(page, "r3")).to_contain_text("Too long to color.")


def test_a_diff_says_which_of_its_sides_has_no_colors(page: Page, app_url: str, tmp_path) -> None:
    large = "\n".join(["x = 1  # " + "long " * 160] * 300)  # few lines, but many characters
    source = tmp_path / "large.csv"
    with source.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["student", "timestamp", "file", "code"])
        w.writerows([["S1", "1", "a.py", large], ["S1", "2", "a.py", "x = 2"]])
        w.writerow(["S1", "3", "a.py", large])
    create_project(page, app_url, fixture=str(source), units=3)
    show_code(page, "diff-prev", "python")
    before, after = unit(page, "r3").get_by_test_id("diff"), unit(page, "r4").get_by_test_id("diff")
    expect(before).to_have_attribute("data-colored", "true")
    expect(before).to_contain_text("Previous unit: Too long to color.")
    expect(after).to_have_attribute("data-colored", "false")
    expect(after).to_contain_text("Too long to color.")
    expect(after).not_to_contain_text("Previous unit: ")


def test_featured_text_stands_out_across_the_whole_width(page: Page, app_url: str) -> None:
    create_project(page, app_url, layout="focus")
    with changed_setup(page) as editor:
        editor.get_by_label("Renderer 3").select_option("featured")
    shown = page.get_by_test_id("unit")
    expect(shown).to_have_attribute("data-unit", "r2")
    text = shown.get_by_test_id("featured")
    expect(text).to_have_count(1)
    expect(text).to_have_text("I liked the loops, mostly.")
    # As wide as the unit, set off from the card by its own background, and larger.
    assert box(text)["width"] > 0.9 * box(shown)["width"]
    style = "(e, p) => getComputedStyle(e)[p]"
    card = shown.locator("[data-slot=card]")
    assert text.evaluate(style, "backgroundColor") != card.evaluate(style, "backgroundColor")
    plain = shown.get_by_text("ana", exact=True)
    assert float(text.evaluate(style, "fontSize")[:-2]) > float(
        plain.evaluate(style, "fontSize")[:-2]
    )
    # Search matches are marked in it as in `text`.
    page.get_by_placeholder("Search (/)").fill("loops")
    expect(text.locator("mark")).to_have_text("loops")
    # In the table it keeps to the size of the cell.
    page.get_by_placeholder("Search (/)").fill("")
    page.get_by_label("Layout", exact=True).select_option("table")
    cell = page.get_by_test_id("featured").first
    expect(cell).to_be_visible()
    table_cell = cell.locator("xpath=ancestor::*[@data-slot='table-cell']")
    assert cell.evaluate(style, "fontSize") == table_cell.evaluate(style, "fontSize")


def test_a_very_long_line_has_no_colors_but_the_others_do(
    page: Page, app_url: str, tmp_path
) -> None:
    def line(length: int) -> str:
        return "return 1  # " + "x" * (length - 12)

    source = tmp_path / "long.csv"
    with source.open("w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(["student", "timestamp", "file", "code"])
        for n, length in enumerate([999, 1_000]):
            w.writerow(["S1", n, "a.py", f"{line(length)}\nreturn 2"])
    create_project(page, app_url, fixture=str(source), units=2)
    show_code(page, "code", "python")
    colored = "els => els.map((e) => e.textContent.slice(0, 8))"
    # Coloring takes a while; it is there for the last line once it is there at all.
    for unit_id, lines in [("r2", ["return", "return"]), ("r3", ["return"])]:
        keywords = unit(page, unit_id).locator(
            "span[style*=--light]", has_text=re.compile("^return$")
        )
        expect(keywords).to_have_count(len(lines))
        assert keywords.evaluate_all(colored) == lines
    expect(unit(page, "r3")).to_contain_text(line(1_000))
