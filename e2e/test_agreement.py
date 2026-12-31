"""Agreement and summaries on screen: the acceptance criteria of SPEC §8 and §9,
except the CSV exports (test_export.py). The project holds the codings of the core's
agreement fixture, so every figure shown can be compared with R's `irr`
(crates/core/tests/fixtures/agreement/README.md)."""

import csv
import json
from collections import Counter
from pathlib import Path

import pytest
from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    coder_file,
    create_project,
    node_action,
    reopen_as,
    saved,
    write_file,
)

FIXTURES = Path(__file__).parents[1] / "crates/core/tests/fixtures/agreement"
CODINGS = FIXTURES / "codings.csv"
ROWS = list(csv.DictReader(CODINGS.read_text().splitlines()))
REFERENCE = {
    (r["code"], r["statistic"]): r["value"]
    for r in csv.DictReader((FIXTURES / "reference.csv").read_text().splitlines())
    if r["case"] == "codings"
}
CODERS = {"ana-0001": "Ana", "bo-0002": "Bo", "cy-0003": "Cy", "di-0004": "Di"}
RATERS = dict(zip(CODERS, ["rater1", "rater2", "rater3", "rater4"], strict=True))
STATISTICS = {
    "percent": "percent_agreement",
    "cohen": "cohen_kappa",
    "fleiss": "fleiss_kappa",
    "krippendorff": "krippendorff_alpha",
}


def codes(rater: str, row: dict) -> set[str]:
    return set(filter(None, row[rater].split(";")))


@pytest.fixture
def project(page: Page, app_url: str) -> Page:
    """A project that holds the four coders' files. The codebook has the group
    Topics with Loops and Recursion, then Tests, Rare, Never and Always. Whoever looks at
    it (Zoe) coded nothing."""
    zoe = create_project(page, app_url, "Zoe", fixture=str(CODINGS), units=len(ROWS))
    add_node(page, "group", "Topics")
    for name in ["Loops", "Recursion"]:
        add_node(page, "code", name, inside="Topics")
    for name in ["Tests", "Rare", "Never", "Always"]:
        add_node(page, "code", name)
    saved(page)
    doc = coder_file(page, zoe)
    nodes = doc["codebooks"]["b_0000000000"]["nodes"]
    ids = {r["name"]["v"]: i for i, r in nodes.items()}
    for coder, name in CODERS.items():
        units = {
            f"r{n}": {"codes": {"t": 1, "v": sorted(ids[c] for c in codes(RATERS[coder], row))}}
            for n, row in enumerate(ROWS, start=2)
            if codes(RATERS[coder], row)
        }
        theirs = doc | {
            "coder": coder,
            "name": {"t": 1, "v": name},
            "units": units,
            "codebooks": {},
        }
        write_file(page, f"coders/{coder}.json", json.dumps(theirs))
    reopen_as(page, "codings", "Zoe")
    expect(page.get_by_test_id("other-codes").first).to_contain_text("Ana")
    return page


def panel(page: Page, name: str) -> None:
    page.get_by_role("button", name=name, exact=True).click()
    expect(page.get_by_role("heading", name=name)).to_be_visible()


def shown(value: str, percent: bool) -> str:
    if value == "":
        return "n/a"
    return f"{float(value) * 100:.1f}%" if percent else f"{float(value):.3f}"


def figures(page: Page) -> dict[str, dict[str, str]]:
    """The values in the table, by code and column."""
    out = {}
    for row in page.get_by_test_id("agreement-row").all():
        out[row.get_by_test_id("chip").inner_text().strip()] = {
            key: row.get_by_test_id(key).get_by_test_id("value").inner_text() for key in STATISTICS
        }
    return out


def test_the_figures_shown_equal_an_independent_implementation(project: Page) -> None:
    page = project
    panel(page, "Agreement")
    # By default everyone who coded something is compared, so not Zoe.
    for name, compared in [("Zoe", False), *((n, True) for n in CODERS.values())]:
        expect(page.get_by_label(name, exact=True)).to_be_checked(checked=compared)
    table = figures(page)
    assert list(table) == ["Loops", "Recursion", "Tests", "Rare", "Never", "Always"]
    for code, row in table.items():
        for key, statistic in STATISTICS.items():
            expected = shown(REFERENCE[code, statistic], key == "percent")
            assert row[key] == expected, (code, statistic)
    expect(page.get_by_test_id("exact-set")).to_contain_text(
        shown(REFERENCE["", "exact_set"], True)
    )
    # Undefined figures say why.
    never = page.get_by_test_id("agreement-row").filter(has_text="Never")
    expect(never.get_by_test_id("fleiss").get_by_test_id("why")).to_have_text(
        "every judgement was the same"
    )
    # The overall rows: over the codes with a value.
    kappas = [float(REFERENCE[c, "cohen_kappa"]) for c in table if REFERENCE[c, "cohen_kappa"]]
    for key, value in [
        ("mean", sum(kappas) / len(kappas)),
        ("min", min(kappas)),
        ("max", max(kappas)),
    ]:
        cell = page.locator(f"[data-testid=overall-row][data-row={key}]").get_by_test_id("cohen")
        expect(cell.get_by_test_id("value")).to_have_text(f"{value:.3f}")
        expect(cell.get_by_test_id("n")).to_have_text("4 codes")
    # The pairs behind a mean, on demand.
    page.get_by_role("button", name="Pairs of coders for Loops").click()
    pairs = page.get_by_test_id("pair")
    expect(pairs).to_have_count(6)
    expect(pairs.first).to_contain_text("Ana and Bo")
    assert [p.get_by_test_id("value").inner_text() for p in pairs.all()] == [
        shown(REFERENCE["Loops", f"cohen_kappa_{a}_{b}"], False)
        for a, b in [(1, 2), (1, 3), (1, 4), (2, 3), (2, 4), (3, 4)]
    ]


def header(page: Page, units: list[dict], raters: list[str]) -> None:
    coded = Counter(min(2, sum(bool(codes(r, u)) for r in raters)) for u in units)
    expect(page.get_by_test_id("agreement-header")).to_contain_text(
        f"{len(units)} units: {coded[2]} compared, {coded[1]} not, because only one of these"
        f" coders coded them, {coded[0]} coded by none of them."
    )
    n = page.get_by_test_id("agreement-row").first.get_by_test_id("krippendorff")
    expect(n.get_by_test_id("n")).to_have_text(f"{coded[2]} units")


def test_changing_scope_or_coders_changes_header_and_rows_together(project: Page) -> None:
    page = project
    for n in range(2, 12):
        page.get_by_label(f"Select unit r{n}", exact=True).click()
    panel(page, "Agreement")
    header(page, ROWS, ["rater1", "rater2", "rater3", "rater4"])
    page.get_by_label("Ana", exact=True).uncheck()
    page.get_by_label("Bo", exact=True).uncheck()
    header(page, ROWS, ["rater3", "rater4"])
    row = page.get_by_test_id("agreement-row").filter(has_text="Tests")
    expect(row.get_by_test_id("cohen").get_by_test_id("value")).to_have_text(
        shown(REFERENCE["Tests", "cohen_kappa_3_4"], False)
    )
    page.get_by_label("Ana", exact=True).check()
    page.get_by_label("Units", exact=True).select_option("units")
    header(page, ROWS[:10], ["rater1", "rater3", "rater4"])
    # One coder is not enough.
    page.get_by_label("Ana", exact=True).uncheck()
    page.get_by_label("Cy", exact=True).uncheck()
    expect(page.get_by_role("alert")).to_contain_text("at least two coders")


def summary(page: Page) -> list[tuple[str, int]]:
    return [
        (r.get_by_test_id("name").inner_text(), int(r.get_by_test_id("total").inner_text()))
        for r in page.get_by_test_id("summary-row").all()
    ]


def counted(rater: str, *names: str) -> int:
    """Units whose coding has any of these codes, counted from the fixture."""
    return sum(bool(codes(rater, row) & set(names)) for row in ROWS)


def test_summary_counts_equal_a_manual_count(project: Page) -> None:
    page = project
    panel(page, "Summary")
    expect(page.get_by_test_id("summary-header")).to_contain_text("0 of 60 units are coded.")
    page.get_by_label("Codes of").select_option(label="Bo")
    coded = sum(bool(codes("rater2", row)) for row in ROWS)
    expect(page.get_by_test_id("summary-header")).to_contain_text(f"{coded} of 60 units are coded.")
    table = summary(page)
    assert table == [
        ("Topics", counted("rater2", "Loops", "Recursion")),
        *(
            (c, counted("rater2", c))
            for c in ["Loops", "Recursion", "Tests", "Rare", "Never", "Always"]
        ),
        ("Nothing applies", 0),
    ]
    assert all(n <= coded for _, n in table)
    first = page.get_by_test_id("summary-row").first
    expect(first.get_by_test_id("share")).to_have_text(f"{100 * table[0][1] / coded:.1f}%")
    # By a field: one column per value, counts restricted to it.
    page.get_by_label("By field").select_option("rater4")
    heads = page.get_by_test_id("value-head").all_inner_texts()
    assert sorted(heads) == sorted({row["rater4"] or "(empty)" for row in ROWS})
    assert heads[-1] == "(empty)"
    loops = page.get_by_test_id("summary-row").nth(1).get_by_test_id("by-value").all_inner_texts()
    per_value = Counter(row["rater4"] or "(empty)" for row in ROWS if "Loops" in row["rater2"])
    assert dict(zip(heads, map(int, loops), strict=True)) == {h: per_value[h] for h in heads}
    # A field with a value per unit is refused.
    page.get_by_label("By field").select_option("unit")
    expect(page.get_by_role("alert")).to_contain_text("60 different values")


def test_merged_codes_count_as_their_target_and_the_consensus_is_a_source(project: Page) -> None:
    page = project
    node_action(page, "Recursion", "Merge into…")
    dialog = page.get_by_role("dialog")
    dialog.get_by_label("Merge into").select_option(label="Tests")
    dialog.get_by_role("button", name="Merge").click()
    expect(dialog).to_have_count(0)
    panel(page, "Compare")
    page.get_by_role("button", name="Use Bo's for unit r3", exact=True).click()
    panel(page, "Summary")
    expect(page.get_by_test_id("summary-header")).to_contain_text("0 of 60")
    page.get_by_label("Codes of").select_option(label="Bo")
    assert dict(summary(page)) == {
        "Topics": counted("rater2", "Loops"),
        "Loops": counted("rater2", "Loops"),
        "Tests": counted("rater2", "Tests", "Recursion"),
        "Rare": counted("rater2", "Rare"),
        "Never": 0,
        "Always": counted("rater2", "Always"),
        "Nothing applies": 0,
    }
    page.get_by_label("Codes of").select_option(label="Consensus")
    expect(page.get_by_test_id("summary-header")).to_contain_text("1 of 60 units are coded.")
    agreed = {("Tests" if c == "Recursion" else c) for c in codes("rater2", ROWS[1])}
    table = dict(summary(page))
    assert {c for c, n in table.items() if n == 1 and c != "Topics"} == agreed
    assert table["Topics"] == int("Loops" in agreed)
    panel(page, "Agreement")
    assert list(figures(page)) == ["Loops", "Tests", "Rare", "Never", "Always"]


def test_pairs_are_not_shown_of_two_coders(project: Page) -> None:
    page = project
    panel(page, "Agreement")
    page.get_by_label("Di", exact=True).uncheck()
    button = page.get_by_role("button", name="Pairs of coders for Tests")
    button.click()
    pairs = page.get_by_test_id("pairs")
    expect(pairs).to_be_visible()
    # With two there is one pair, whose figure is in the row already.
    page.get_by_label("Cy", exact=True).uncheck()
    expect(pairs).to_have_count(0)
    expect(button).to_have_count(0)
    expect(page.get_by_role("alert")).to_have_count(0)
    page.get_by_label("Cy", exact=True).check()
    expect(button).to_be_visible()
    expect(page.get_by_role("alert")).to_have_count(0)
