"""Two copies of a project that were coded apart become one file (SPEC §3.7), or the app says why
not. What can be merged is tested in the core (crates/core/tests/combine.rs)."""

import io
import json
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Page, expect

from helpers import zipped_fixture

pytestmark = pytest.mark.usefixtures("working_copies")


def zipped(name: str, files: dict[str, bytes]) -> dict:
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path, content in files.items():
            z.writestr(path, content)
    return {"name": name, "mimeType": "application/zip", "buffer": made.getvalue()}


def parts(remove: str | None = None) -> dict[str, bytes]:
    """The files of the fixture, which Ana and Bo coded, without one of them."""
    with zipfile.ZipFile(io.BytesIO(zipped_fixture()["buffer"])) as z:
        return {n: z.read(n) for n in z.namelist() if n != remove}


def reviewer(coder: str, name: str, code: str) -> bytes:
    """Somebody who applied a code of their own to one unit."""

    def reg(value: object) -> dict:
        return {"t": 1_800_000_000_000, "v": value}

    code_id = f"c_000001{coder[-4:]}"
    return json.dumps(
        {
            "format": "annotation-station/coder",
            "version": 2,
            "project": "p_0000000001",
            "coder": coder,
            "name": reg(name),
            "units": {"r1": {"codes": reg([code_id])}},
            "codebook": {code_id: {"name": reg(code)}},
            "consensus": {},
        }
    ).encode()


def merge(page: Page, first: dict, second: dict) -> None:
    page.get_by_label("First project (.zip)").set_input_files(first)
    page.get_by_label("Second project (.zip)").set_input_files(second)
    page.get_by_role("button", name="Merge", exact=True).click()


def test_two_reviewers_become_one_project(page: Page, app_url: str, tmp_path: Path) -> None:
    # Cy and Dee each joined their own copy of Ana's project.
    ana = parts("coders/bo-0002.json")
    cy, dee = reviewer("cy-0003", "Cy", "Boredom"), reviewer("dee-0004", "Dee", "Awe")
    untouched = zipped("ours.zip", ana)
    ours = zipped("ours.zip", ana | {"coders/dee-0004.json": dee})
    theirs = zipped("theirs.zip", ana | {"coders/cy-0003.json": cy})

    page.goto(app_url)
    page.get_by_role("button", name="Merge two projects").click()
    expect(page.get_by_role("button", name="Merge", exact=True)).to_be_disabled()
    # The same work twice is a mistake, and is said to be one.
    merge(page, untouched, theirs)
    expect(page.get_by_role("alert")).to_contain_text("Everything in ours.zip is already in")
    expect(page.get_by_role("button", name="Download merged project")).to_have_count(0)

    merge(page, ours, theirs)
    expect(page.get_by_role("alert")).to_have_count(0)
    said = page.get_by_test_id("merged")
    expect(said).to_contain_text("Cy: 1 unit coded (from theirs.zip)")
    expect(said).to_contain_text("Dee: 1 unit coded (from ours.zip)")
    expect(said).to_contain_text("(from ours.zip and theirs.zip)")
    with page.expect_download() as info:
        page.get_by_role("button", name="Download merged project").click()
    made = tmp_path / info.value.suggested_filename
    info.value.save_as(made)
    assert made.name.endswith("-merged.zip")
    page.get_by_role("button", name="Close", exact=True).first.click()

    page.set_input_files("#project-bundle", made)
    for name in ["Ana", "Cy", "Dee"]:
        expect(page.get_by_label(name)).to_be_visible()


def test_different_projects_are_refused_with_the_reasons(page: Page, app_url: str) -> None:
    other = parts("coders/ana-0001.json")
    units = json.loads(other["data/units.json"])
    units["units"][0]["fields"]["text"] = "Somebody edited <b>this</b>."
    other["data/units.json"] = json.dumps(units).encode()
    page.goto(app_url)
    page.get_by_role("button", name="Merge two projects").click()
    merge(page, zipped_fixture(), zipped("other.zip", other))
    alert = page.get_by_role("alert")
    expect(alert).to_contain_text("Nothing was changed")
    expect(alert).to_contain_text("Units whose data is not the same")
    expect(page.get_by_role("button", name="Download merged project")).to_have_count(0)
    # Choosing another file takes the message away; a file that is no project is named.
    page.get_by_label("Second project (.zip)").set_input_files(
        {"name": "notes.zip", "mimeType": "application/zip", "buffer": b"no zip"}
    )
    expect(alert).to_have_count(0)
    page.get_by_role("button", name="Merge", exact=True).click()
    expect(alert).to_contain_text("notes.zip: not a readable project .zip")
