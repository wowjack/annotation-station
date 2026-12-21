"""Projects from an earlier major version (docs/VERSIONING.md, SPEC §2.6): opening one says what
changed, keeps the files as they were in the browser, and converts only once the user goes
on. The projects are the frozen ones of crates/core/tests/fixtures/compat."""

import io
import json
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Page, expect

from helpers import list_dir, read_file, write_file

COMPAT = Path(__file__).parents[1] / "crates/core/tests/fixtures/compat"


def frozen(version: str) -> dict[str, bytes]:
    """A frozen project's files by path."""
    root = COMPAT / version / "project"
    return {
        str(p.relative_to(root)): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()
    }


def zipped(files: dict[str, bytes], name: str = "old.zip") -> dict:
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path, content in files.items():
            z.writestr(path, content)
    return {"name": name, "mimeType": "application/zip", "buffer": made.getvalue()}


def unzipped(path: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(path) as z:
        return {name: z.read(name) for name in z.namelist()}


def bring_in(page: Page, app_url: str, file: dict) -> None:
    page.goto(app_url)
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()
    page.set_input_files("#project-bundle", file)


def notice(page: Page):
    return page.get_by_test_id("conversion-notice")


def originals_from(page: Page, button: str, to: Path) -> dict[str, bytes]:
    with page.expect_download() as info:
        page.get_by_role("button", name=button).click()
    info.value.save_as(to)
    return unzipped(to)


@pytest.mark.usefixtures("working_copies")
def test_a_project_from_version_1_is_explained_kept_and_converted(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    files = frozen("1.x")
    bring_in(page, app_url, zipped(files))
    expect(page.get_by_role("heading", name="Made with an earlier version")).to_be_visible()
    expect(notice(page)).to_contain_text("made with Annotation Station 1.x")
    expect(notice(page)).to_contain_text("What changed in version 2.0")
    expect(page.get_by_test_id("conversion-losses")).to_contain_text(
        "coders/alex-7f3a.json: The views this coder shared are not kept."
    )
    expect(notice(page)).to_contain_text("kept in this browser")
    got = originals_from(page, "Download the files as they were (.zip)", tmp_path / "a.zip")
    assert got == files

    page.get_by_role("button", name="Open and convert").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    page.get_by_label("Eve").check()
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)

    page.get_by_role("button", name="Project info").click()
    kept = page.get_by_test_id("backups")
    expect(kept).to_contain_text("Made with version 1.x")
    got = originals_from(page, "Download the files from version 1.x", tmp_path / "b.zip")
    assert got == files

    # Told once: opening it again goes straight to "Who are you?".
    page.get_by_role("button", name="Close project").click()
    page.get_by_role("button", name="Open Intro CS reflections, Fall 2026").click()
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(notice(page)).to_have_count(0)


@pytest.mark.usefixtures("working_copies")
def test_cancel_goes_back_and_the_notice_comes_again(page: Page, app_url: str) -> None:
    bring_in(page, app_url, zipped(frozen("1.x")))
    expect(notice(page)).to_be_visible()
    page.get_by_role("button", name="Cancel").click()
    expect(page.get_by_role("button", name="New project")).to_be_visible()
    page.get_by_role("button", name="Open Intro CS reflections, Fall 2026").click()
    expect(notice(page)).to_be_visible()


@pytest.mark.usefixtures("working_copies")
def test_a_project_of_this_version_opens_without_a_word(page: Page, app_url: str) -> None:
    bring_in(page, app_url, zipped(frozen("2.0")))
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(notice(page)).to_have_count(0)


@pytest.mark.usefixtures("working_copies")
def test_a_project_from_a_newer_version_is_refused(page: Page, app_url: str) -> None:
    files = frozen("2.0")
    project = json.loads(files["project.json"])
    project["version"] = "99.0"
    files["project.json"] = json.dumps(project).encode()
    bring_in(page, app_url, zipped(files))
    expect(page.get_by_role("alert")).to_contain_text("saved by Annotation Station 99.0")
    expect(page.get_by_role("alert")).to_contain_text("reload the page")


@pytest.mark.only_browser("chromium")
@pytest.mark.usefixtures("fake_folder")
def test_a_folder_from_version_1_is_untouched_until_the_user_goes_on(
    page: Page, app_url: str
) -> None:
    files = frozen("1.x")
    page.goto(app_url)
    for path, content in files.items():
        write_file(page, path, content.decode())
    page.get_by_role("button", name="Open project folder").click()
    expect(notice(page)).to_be_visible()
    page.get_by_role("button", name="Cancel").click()
    for path, content in files.items():
        assert read_file(page, path) == content.decode(), path

    page.get_by_role("button", name="Open project folder").click()
    page.get_by_role("button", name="Open and convert").click()
    page.get_by_label("Eve").check()
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("save-status")).to_have_text("Saved", timeout=10_000)
    # Only the coder's own file is converted; the others are theirs to convert.
    assert json.loads(read_file(page, "coders/eve-6a7b.json"))["version"] == "2.0"
    for path, content in files.items():
        if path != "coders/eve-6a7b.json":
            assert read_file(page, path) == content.decode(), path
    assert sorted(list_dir(page, "coders")) == sorted(
        p.removeprefix("coders/") for p in files if p.startswith("coders/")
    )
