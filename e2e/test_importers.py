"""Every importer from the wizard, and its options as a form (SPEC §2). What the importers make of a
table is tested in the core (crates/core/tests/suite/import.rs)."""

import io
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

from playwright.sync_api import FilePayload, Page, expect

from adding_units import added, table
from helpers import FAILING_WRITES, saved, screen, texts

SOURCES = Path(__file__).parents[1] / "crates/core/tests/fixtures/import"
XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"


def workbook(name: str, sheets: dict[str, list[list[str]]]) -> FilePayload:
    """An .xlsx file of texts, as small as one can be."""
    ns = "http://schemas.openxmlformats.org"
    main, office = f"{ns}/spreadsheetml/2006/main", f"{ns}/officeDocument/2006/relationships"
    package = f"{ns}/package/2006"
    names = "".join(
        f'<sheet name="{escape(sheet)}" sheetId="{i}" r:id="rId{i}"/>'
        for i, sheet in enumerate(sheets, 1)
    )
    links = "".join(
        f'<Relationship Id="rId{i}" Type="{office}/worksheet" Target="worksheets/sheet{i}.xml"/>'
        for i in range(1, len(sheets) + 1)
    )
    files = {
        "[Content_Types].xml": f'<Types xmlns="{package}/content-types">'
        '<Default Extension="rels" '
        'ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/></Types>',
        "_rels/.rels": f'<Relationships xmlns="{package}/relationships"><Relationship Id="rId1" '
        f'Type="{office}/officeDocument" Target="xl/workbook.xml"/></Relationships>',
        "xl/workbook.xml": f'<workbook xmlns="{main}" xmlns:r="{office}">'
        f"<sheets>{names}</sheets></workbook>",
        "xl/_rels/workbook.xml.rels": f'<Relationships xmlns="{package}/relationships">'
        f"{links}</Relationships>",
    }
    for i, rows in enumerate(sheets.values(), 1):
        cells = "".join(
            f'<row r="{r}">'
            + "".join(
                f'<c r="{chr(64 + c)}{r}" t="inlineStr"><is><t>{escape(text)}</t></is></c>'
                for c, text in enumerate(row, 1)
            )
            + "</row>"
            for r, row in enumerate(rows, 1)
        )
        files[f"xl/worksheets/sheet{i}.xml"] = (
            f'<worksheet xmlns="{main}"><sheetData>{cells}</sheetData></worksheet>'
        )
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path, content in files.items():
            z.writestr(path, content)
    return {"name": name, "mimeType": XLSX, "buffer": made.getvalue()}


def wizard(page: Page, app_url: str, source: FilePayload | Path) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", source)


def previews(page: Page, text: str) -> None:
    expect(page.get_by_test_id("preview-total")).to_have_text(text)


def create(page: Page, name: str = "Ana") -> None:
    page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Create project").click()
    page.get_by_role("button", name="Later").click()
    saved(page)


def test_a_survey_is_read_one_answer_at_a_time(page: Page, app_url: str) -> None:
    wizard(page, app_url, SOURCES / "wide-csv-survey-export/survey.csv")
    page.get_by_role("group", name="Importer").get_by_label("One row per").nth(1).check()
    # A question has to be chosen first.
    expect(page.get_by_test_id("preview-error")).to_be_visible()
    questions = page.get_by_role("group", name="Question columns")
    for question in ["Q1", "Q2", "Q3"]:
        questions.get_by_label(question, exact=True).check()
    page.get_by_role("group", name="ID columns").get_by_label("ResponseId").check()
    page.get_by_label("Label row").fill("2")
    page.get_by_label("First data row").fill("4")
    expect(page.get_by_test_id("preview-total")).to_contain_text("7 units")
    page.get_by_label("Skip empty answers").uncheck()
    expect(page.get_by_test_id("preview-total")).to_contain_text("9 units")
    page.get_by_label("Skip empty answers").check()
    expect(page.get_by_test_id("preview-total")).to_contain_text("7 units")
    create(page)
    expect(page.get_by_test_id("position")).to_have_text("1 of 7")
    # The questions are in the units as the label row has them.
    expect(page.get_by_test_id("unit")).to_contain_text("What was hard, if anything?")


def test_every_sheet_of_a_workbook_is_a_group(page: Page, app_url: str) -> None:
    rows = [["time", "said"], ["1", "Well & good"], ["2", "Hmm"]]
    wizard(page, app_url, workbook("talks.xlsx", {"P1": rows, "P2": rows[:2], "Notes": rows}))
    page.get_by_role("group", name="Importer").get_by_label("One sheet per").check()
    previews(page, "5 units, fields: participant, time, said.")
    page.get_by_role("group", name="Sheets").get_by_label("Notes").uncheck()
    previews(page, "3 units, fields: participant, time, said.")
    # The name can be typed anew, during which there is none for a moment.
    field = page.get_by_label("Name of the sheet field")
    field.fill("")
    expect(field).to_have_value("")
    field.press_sequentially("who")
    previews(page, "3 units, fields: who, time, said.")
    create(page)
    expect(page.get_by_test_id("position")).to_have_text("1 of 3")
    expect(page.get_by_test_id("unit")).to_contain_text("Well & good")


def test_the_row_with_the_names_can_be_typed_anew(page: Page, app_url: str) -> None:
    wizard(page, app_url, SOURCES / "long-csv-header-row-2/export.csv")
    row = page.get_by_label("Header row")
    expect(row).to_have_value("1")
    row.press("End")
    row.press("Backspace")
    # It does not come back while one writes. Without one, the first row counts.
    expect(row).to_have_value("")
    row.press("2")
    expect(row).to_have_value("2")
    previews(page, "1 units, fields: name, score, comment.")
    row.press("Backspace")
    expect(row).to_have_value("")
    row.blur()
    expect(row).to_have_value("1")
    row.fill("99")
    expect(page.get_by_test_id("preview-error")).to_be_visible()
    expect(row).to_have_value("99")
    row.fill("2")
    create(page)
    screen(page, "Project info")
    expect(page.get_by_test_id("batch")).to_contain_text("header_row: 2")


def test_units_of_other_kinds_of_files_are_added(page: Page, app_url: str) -> None:
    wizard(page, app_url, SOURCES / "long-tsv/answers.tsv")
    page.get_by_role("group", name="ID columns").get_by_label("pid").check()
    previews(page, "3 units, fields: pid, answer.")
    create(page)
    screen(page, "Project info")
    page.get_by_role("button", name="Add units from a file…").click()
    rows = [["pid", "answer"], ["p3", "ümlaut"], ["p4", "from a workbook"]]
    page.set_input_files("#source-file", workbook("more.xlsx", {"Sheet": rows}))
    page.get_by_role("button", name="Add 1 unit", exact=True).click()
    added(page, "1 unit was added from more.xlsx")


def test_a_file_that_cannot_be_read_says_why(page: Page, app_url: str) -> None:
    wizard(page, app_url, table("a,b\n", "notes.txt"))
    expect(page.get_by_text("No importer reads .txt files.")).to_be_visible()
    # Nothing is left of it once another one is chosen.
    page.set_input_files("#source-file", SOURCES / "long-csv-not-utf8/latin1.csv")
    expect(page.get_by_role("alert")).to_contain_text("latin1.csv is not UTF-8 text (line 2)")
    page.set_input_files("#source-file", table("text\none\n", "good.csv"))
    previews(page, "1 units, fields: text.")
    # Choosing nothing takes the file away.
    page.set_input_files("#source-file", [])
    expect(page.get_by_test_id("preview-total")).to_have_count(0)
    expect(page.get_by_role("group", name="Importer")).to_have_count(0)


def test_a_project_that_cannot_be_stored_can_be_made_once_there_is_space(
    page: Page, app_url: str
) -> None:
    wizard(page, app_url, table("text\none\ntwo\n"))
    page.evaluate(FAILING_WRITES)
    page.get_by_label("Your name").fill("Ana")
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_role("alert")).to_contain_text("injected failure")
    page.evaluate("window.__failWrites = false")
    create(page)
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_test_id("project")).to_have_count(1)


# Writes wait until the page says otherwise.
SLOW_WRITES = """() => {
  const original = FileSystemFileHandle.prototype.createWritable;
  const free = new Promise((resolve) => { window.__write = resolve; });
  FileSystemFileHandle.prototype.createWritable = async function (...args) {
    await free;
    return original.apply(this, args);
  };
}"""


def test_a_project_can_be_cancelled_until_it_is_being_made(page: Page, app_url: str) -> None:
    wizard(page, app_url, table("text\none\n"))
    previews(page, "1 units, fields: text.")
    cancel = page.get_by_role("button", name="Cancel")
    cancel.click()
    expect(page.get_by_role("button", name="New project")).to_be_enabled()
    expect(page.get_by_test_id("project")).to_have_count(0)

    wizard(page, app_url, table("text\none\n"))
    page.evaluate(SLOW_WRITES)
    page.get_by_label("Your name").fill("Ana")
    page.get_by_role("button", name="Create project").click()
    expect(cancel).to_be_disabled()
    page.evaluate("window.__write()")
    page.get_by_role("button", name="Later").click()
    assert texts(page.get_by_test_id("project-name")) == ["more"]
