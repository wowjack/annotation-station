"""Exports and codebook import in the app: the acceptance criteria of SPEC §10, and the
CSV criteria of §8 and §9 (milestone M8). The project is the core's export fixture, so
what is downloaded here must equal the golden files `crates/core/tests/export.rs` checks
(crates/core/tests/fixtures/export)."""

import csv
import io
import json
import re
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Page, expect

from helpers import (
    add_node,
    coder_file,
    create_project,
    menu,
    open_project,
    sync_now,
    write_file,
)

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

FIXTURES = Path(__file__).parents[1] / "crates/core/tests/fixtures/export"
PROJECT = FIXTURES / "project"
FILES = ["project.json", "data/units.json", "coders/ana-0001.json", "coders/bo-0002.json"]
SHEET = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def golden(name: str) -> bytes:
    return (FIXTURES / "expected" / name).read_bytes()


@pytest.fixture
def project(page: Page, app_url: str) -> Page:
    """The fixture project, opened by Ana."""
    page.goto(app_url)
    expect(page.get_by_role("button", name="Open project folder")).to_be_visible()
    for path in FILES:
        write_file(page, path, (PROJECT / path).read_text())
    open_project(page, app_url)
    page.get_by_label("Ana").check()
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved")
    return page


def download(page: Page, button: str) -> tuple[str, bytes]:
    """Clicks a download button; returns the file's name and content."""
    with page.expect_download() as info:
        page.get_by_role("button", name=button, exact=True).click()
    return info.value.suggested_filename, Path(info.value.path()).read_bytes()


def open_export(page: Page):
    page.get_by_role("button", name="Export", exact=True).click()
    dialog = page.get_by_role("dialog")
    expect(dialog.get_by_role("heading", name="Export")).to_be_visible()
    return dialog


def sheets(workbook: bytes) -> dict[str, list[list[str]]]:
    """The cells of a workbook, all of which must be strings."""
    with zipfile.ZipFile(io.BytesIO(workbook)) as z:
        strings = [
            "".join(t.text or "" for t in si.iter(f"{SHEET}t"))
            for si in ET.fromstring(z.read("xl/sharedStrings.xml"))
        ]
        names = [
            s.get("name") for s in ET.fromstring(z.read("xl/workbook.xml")).iter(f"{SHEET}sheet")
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
                    column = re.match("[A-Z]", cell.get("r")).group()
                    cells[ord(column) - ord("A")] = strings[int(cell.find(f"{SHEET}v").text)]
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
    assert name == "caf-notes-pilot.zip"
    with zipfile.ZipFile(io.BytesIO(bundle)) as z:
        assert {n: z.read(n) for n in z.namelist()} == {
            path: (PROJECT / path).read_bytes() for path in FILES
        }


def rows(content: bytes) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(content.decode("utf-8-sig"), newline="")))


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
        check(row, row.get_by_test_id("chip").inner_text(), True)
    for row in page.get_by_test_id("overall-row").all():
        check(row, row.get_attribute("data-row"), False)

    # The file answers the question on screen, also after it changes.
    page.get_by_label("Units", exact=True).select_option("view")
    _, content = download(page, "Download CSV")
    view = page.get_by_label("Units", exact=True).locator("option:checked").inner_text()
    assert {r["scope"] for r in rows(content)} == {
        view.replace("Units shown (all)", "all units").replace("Units", "units", 1)
    }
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
    assert len(shown) == len(exported) == 9
    values = [c for c in exported[0] if c.startswith("condition=")]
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
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)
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
        ("units.json", (PROJECT / "data/units.json").read_bytes(), 'of kind "units"'),
        ("photo.json", b"\xff\xd8\xff\xe0", "photo.json was not imported"),
        (
            "newer.json",
            golden("codebook.json").replace(b'"2.0"', b'"99.0"'),
            "newer than this one",
        ),
        ("big.json", b" " * (5 * 1024 * 1024 + 1), "5 MB"),
    ]:
        choose_codebook(page, name, content)
        expect(error).to_contain_text(message)
        expect(page.get_by_test_id("node")).to_have_count(1)
        error.get_by_role("button", name="Dismiss").click()


def test_the_dialog_says_what_exports_leave_out(project: Page) -> None:
    page = project
    dialog = open_export(page)
    expect(dialog.get_by_test_id("not-in-bundle")).to_have_count(0)
    write_file(page, "coders/cy-0003.json", "{")
    sync_now(page)
    expect(dialog.get_by_test_id("not-in-bundle")).to_contain_text("cy-0003.json", timeout=10_000)
    _, bundle = download(page, "Download project")
    with zipfile.ZipFile(io.BytesIO(bundle)) as z:
        assert z.namelist() == FILES
