"""Exports and codebook import in the app: the acceptance criteria of SPEC §10, and the
CSV criteria of §8 and §9. The project is the core's export fixture, so
what is downloaded here must equal the golden files `crates/core/tests/suite/export.rs` checks
(crates/core/tests/fixtures/export)."""

import csv
import io
import json
import re
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Locator, Page, expect

from helpers import (
    add_node,
    attribute,
    coder_file,
    create_project,
    download,
    filter_by_code,
    menu,
    open_export,
    open_fixture,
)

FIXTURES = Path(__file__).parents[1] / "crates/core/tests/fixtures/export"
PROJECT = FIXTURES / "project"
DATA = "data/d_0000000001.json"
FILES = ["project.json", DATA, "coders/ana-0001.json", "coders/bo-0002.json"]
SHEET = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def golden(name: str) -> bytes:
    return (FIXTURES / "expected" / name).read_bytes()


@pytest.fixture
def project(page: Page, app_url: str) -> Page:
    """The fixture project, opened by Ana."""
    open_fixture(page, app_url)
    return page


def column(cell: str) -> int:
    """The number of the column that a cell is in: 0 for `A1`, 26 for `AA1`."""
    letters = re.match(r"[A-Z]+", cell)
    assert letters, cell
    number = 0
    for letter in letters.group():
        number = 26 * number + ord(letter) - ord("A") + 1
    return number - 1


def test_a_column_after_z_is_read_as_what_it_is() -> None:
    assert [column(cell) for cell in ["A1", "Z9", "AA10", "AZ1", "BA1"]] == [0, 25, 26, 51, 52]


def sheets(workbook: bytes) -> dict[str, list[list[str]]]:
    """The cells of a workbook, all of which must be strings."""
    with zipfile.ZipFile(io.BytesIO(workbook)) as z:
        strings = [
            "".join(t.text or "" for t in si.iter(f"{SHEET}t"))
            for si in ET.fromstring(z.read("xl/sharedStrings.xml"))
        ]
        names = [
            s.get("name", "")
            for s in ET.fromstring(z.read("xl/workbook.xml")).iter(f"{SHEET}sheet")
        ]
        out = {}
        for i, name in enumerate(names, start=1):
            sheet = ET.fromstring(z.read(f"xl/worksheets/sheet{i}.xml"))
            assert not list(sheet.iter(f"{SHEET}f")), "a formula"
            out[name] = []
            for row in sheet.iter(f"{SHEET}row"):
                cells = {}
                for cell in row:
                    assert cell.get("t") == "s"
                    cells[column(cell.get("r", ""))] = strings[int(cell.findtext(f"{SHEET}v", ""))]
                out[name].append(
                    [
                        cells.get(c, "")
                        for c in range(len(out[name][0]) if out[name] else len(cells))
                    ]
                )
        return out


def test_every_project_export_equals_its_golden_file(project: Page) -> None:
    page = project
    open_export(page)
    assert download(page, "Download Codes") == ("codes.csv", golden("codes.csv"))
    assert download(page, "Download Codebook") == ("codebook.json", golden("codebook.json"))
    name, workbook = download(page, "Download Workbook")
    assert name == "annotations.xlsx"
    assert sheets(workbook) == json.loads(golden("annotations.xlsx.json"))
    name, bundle = download(page, "Download project")
    assert re.fullmatch(r"caf-notes-pilot-ana-\d{4}-\d\d-\d\d\.zip", name)
    with zipfile.ZipFile(io.BytesIO(bundle)) as z:
        files = {n: z.read(n) for n in z.namelist()}
    assert json.loads(files.pop("export.json"))["by"] == "ana-0001"
    assert files == {path: (PROJECT / path).read_bytes() for path in FILES}


def rows(content: bytes) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(content.decode("utf-8-sig"), newline="")))


def shown_row(page: Page, name: str) -> Locator:
    """The row of a code in the table of agreement."""
    chip = page.get_by_test_id("chip").get_by_text(name, exact=True)
    return page.get_by_test_id("agreement-row").filter(has=chip)


def test_agreement_csv_has_the_numbers_shown(project: Page) -> None:
    page = project
    page.get_by_role("button", name="Agreement", exact=True).click()
    name, content = download(page, "Download CSV")
    assert (name, content) == ("agreement.csv", golden("agreement.csv"))
    exported = {r["code"] or r["row"]: r for r in rows(content)}
    columns = {
        "percent": ("percent_agreement", "pa_comparisons"),
        "cohen": ("cohen_kappa", "cohen_pairs"),
        "fleiss": ("fleiss_kappa", "fleiss_units"),
        "krippendorff": ("krippendorff_alpha", "alpha_units"),
    }

    def check(row, name: str, with_n: bool) -> None:
        for key, (value, n) in columns.items():
            cell = row.get_by_test_id(key)
            number = exported[name][value]
            if number == "":
                shown = "n/a"
            elif key == "percent":
                shown = f"{100 * float(number):.1f}%"
            else:
                shown = f"{float(number):.3f}"
            assert cell.get_by_test_id("value").inner_text() == shown, (name, key)
            if with_n and number:
                assert cell.get_by_test_id("n").inner_text().split()[0] == exported[name][n]

    shown = page.get_by_test_id("agreement-row").all()
    assert len(shown) == 6
    for row in shown:
        check(row, row.get_by_test_id("chip").inner_text().strip(), True)
    for row in page.get_by_test_id("overall-row").all():
        check(row, attribute(row, "data-row"), False)

    # The file answers the question on screen, also after it changes: here to the two units that Ana
    # coded with Frustration, on one of which Bo did not see it.
    assert {r["units_in_scope"] for r in rows(content)} == {"7"}
    page.get_by_role("button", name="Agreement", exact=True).click()
    filter_by_code(page, "Frustration", "me")
    page.get_by_role("button", name="Agreement", exact=True).click()
    page.get_by_label("Units", exact=True).select_option("view")
    view = page.get_by_label("Units", exact=True).locator("option:checked").inner_text()
    assert view.startswith("Units where: ")
    expect(shown_row(page, "Frustration").get_by_test_id("percent")).to_contain_text("50.0%")
    _, content = download(page, "Download CSV")
    exported = {r["code"] or r["row"]: r for r in rows(content)}
    assert {(r["scope"], r["units_in_scope"]) for r in exported.values()} == {
        (view.replace("Units", "units", 1), "2")
    }
    assert exported["Frustration"]["percent_agreement"] == "0.5"
    for row in page.get_by_test_id("agreement-row").all():
        check(row, row.get_by_test_id("chip").inner_text().strip(), True)
    # No answer, no file.
    page.get_by_label("Bo", exact=True).uncheck()
    expect(page.get_by_role("button", name="Download CSV")).to_be_disabled()


def test_summary_csv_has_the_numbers_shown(project: Page) -> None:
    page = project
    page.get_by_role("button", name="Summary", exact=True).click()
    page.get_by_label("By field").select_option("condition")
    name, content = download(page, "Download CSV")
    assert (name, content) == ("summary.csv", golden("summary.csv"))
    page.get_by_label("Codes of").select_option("consensus")
    _, content = download(page, "Download CSV")
    exported = rows(content)
    shown = page.get_by_test_id("summary-row").all()
    assert len(shown) == len(exported) == 10
    values = [c for c in exported[0] if c.startswith("condition=")]
    assert exported[-1]["kind"] == "nothing"
    exported[-1]["name"] = "Nothing applies"
    for row, file_row in zip(shown, exported, strict=True):
        assert row.get_by_test_id("name").inner_text() == file_row["name"]
        assert row.get_by_test_id("total").inner_text() == file_row["total"]
        share = 100 * int(file_row["total"]) / int(file_row["units_coded"])
        assert row.get_by_test_id("share").inner_text() == f"{share:.1f}%"
        by_value = row.get_by_test_id("by-value").all_inner_texts()
        assert by_value == [file_row[v] for v in values]


def choose_codebook(page: Page, name: str, content: bytes) -> None:
    with page.expect_file_chooser() as chooser:
        menu(page, "Codebook actions", "Import codebook…")
    chooser.value.set_files({"name": name, "mimeType": "application/json", "buffer": content})


def test_a_codebook_file_reproduces_the_codebook_in_a_new_project(page: Page, app_url: str) -> None:
    me = create_project(page, app_url, "Zoe")
    choose_codebook(page, "codebook.json", golden("codebook.json"))
    expect(page.get_by_test_id("imported")).to_have_text("Added 8 nodes from codebook.json.")
    tree = page.get_by_test_id("node").evaluate_all(
        """(nodes) => nodes.map((n) => [
          Number(n.getAttribute("aria-level")), n.querySelector(".truncate").textContent.trim()])"""
    )
    assert tree == [
        [1, "Affect"],
        [2, "Joy"],
        [2, "Frustration"],
        [2, "Mixed, both"],
        [3, "Ambivalent"],
        [1, "=1+1"],
        [1, "Rien du tout — ∅"],
        [1, "Process"],
    ]
    open_export(page)
    assert download(page, "Download Codebook")[1] == golden("codebook.json")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    assert len(coder_file(page, me)["codebooks"]["b_0000000000"]["nodes"]) == 8

    # Importing again adds everything again, and the names are marked as duplicates.
    choose_codebook(page, "codebook.json", golden("codebook.json"))
    expect(page.get_by_test_id("node")).to_have_count(16)
    expect(page.get_by_text("duplicate", exact=True)).to_have_count(16)


def test_a_file_that_is_no_codebook_is_refused(page: Page, app_url: str) -> None:
    create_project(page, app_url, "Zoe")
    add_node(page, "code", "Mine")
    error = page.get_by_test_id("command-error")
    for name, content, message in [
        ("data.json", (PROJECT / DATA).read_bytes(), 'of kind "data"'),
        ("photo.json", b"\xff\xd8\xff\xe0", "photo.json was not imported"),
        (
            "newer.json",
            golden("codebook.json").replace(b'"1.0"', b'"99.0"'),
            "newer than this one",
        ),
        ("big.json", b" " * (5 * 1024 * 1024 + 1), "5 MB"),
    ]:
        choose_codebook(page, name, content)
        expect(error).to_contain_text(message)
        expect(page.get_by_test_id("node")).to_have_count(1)
        error.get_by_role("button", name="Dismiss").click()
