"""Every screen, in the light and the dark theme, passes axe-core's WCAG 2.1 A and AA rules
(labels, roles, names, contrast) and works by keyboard (milestone M10). Automated rules find
only part of what can be wrong; TESTING.md says what else to try by hand."""

import io
import re
import zipfile
from pathlib import Path

import pytest
from playwright.sync_api import Locator, Page, expect

from helpers import (
    FIXTURES,
    add_node,
    changed_setup,
    choose_folder,
    choose_layout,
    code,
    create_project,
    filter_menu,
    node_action,
    open_picker,
    open_project,
    sync_now,
    write_file,
    zipped_fixture,
)
from test_renderers import show_code

pytestmark = [pytest.mark.only_browser("chromium"), pytest.mark.usefixtures("fake_folder")]

ROOT = Path(__file__).parents[1]
AXE = (ROOT / "web/node_modules/axe-core/axe.min.js").read_text()
TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "best-practice"]
PROJECT = ROOT / "crates/core/tests/fixtures/export/project"
FILES = ["project.json", "data/units.json", "coders/ana-0001.json", "coders/bo-0002.json"]

# Colors in the middle of a fade are not the ones to judge.
STILL = """() => document.getAnimations().every(
  (a) => a.playState !== "running" || a.effect.getTiming().iterations === Infinity)"""
RUN = """async (tags) => (await axe.run(document, { runOnly: tags })).violations.flatMap((v) =>
  v.nodes.map((n) => `${v.id}: ${n.target.join(" ")}\n    ${n.any.concat(n.all, n.none)
    .map((c) => c.message).join("; ")}`))"""


class Audit:
    """Runs axe on each screen and reports every violation at the end."""

    def __init__(self, page: Page) -> None:
        self.page = page
        self.found: list[str] = []

    def check(self, screen: str, *ignored: str) -> None:
        # Not wait_for_function: it evaluates strings in the page, which the policy forbids.
        for _ in range(100):
            if self.page.evaluate(STILL):
                break
            self.page.wait_for_timeout(50)
        self.page.evaluate(AXE)
        self.found += [
            f"[{screen}] {v}"
            for v in self.page.evaluate(RUN, TAGS)
            if v.split(":")[0] not in ignored
        ]


@pytest.fixture(params=["light", "dark"])
def audit(request, page: Page):
    page.emulate_media(color_scheme=request.param)
    audit = Audit(page)
    yield audit
    dark = page.evaluate("document.documentElement.classList.contains('dark')")
    assert dark == (request.param == "dark")
    assert not audit.found, "\n" + "\n".join(audit.found)


def test_opening_screens(audit: Audit, page: Page, app_url: str) -> None:
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_be_visible()
    audit.check("home")
    page.get_by_role("button", name="New project").click()
    audit.check("new project, in the browser")
    choose_folder(page)
    page.set_input_files("#source-file", FIXTURES / "responses.csv")
    expect(page.get_by_test_id("preview-total")).to_be_visible()
    audit.check("new project")
    create_project(page, app_url, "Alex")
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_role("list", name="Coders of reflections")).to_be_visible()
    audit.check("home with a project folder")
    page.set_input_files("#project-bundle", zipped_fixture())
    page.get_by_label("Ana").check()
    page.get_by_role("button", name="Continue").click()
    page.get_by_role("button", name="Export").click()
    expect(page.get_by_test_id("download-status")).to_be_visible()
    audit.check("export from the browser")
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Close project").click()
    expect(page.get_by_test_id("progress")).to_have_count(2)
    audit.check("home with both")
    page.get_by_role("button", name="Merge two projects").click()
    for label in ["First project (.zip)", "Second project (.zip)"]:
        page.get_by_label(label).set_input_files(zipped_fixture())
    page.get_by_role("button", name="Merge", exact=True).click()
    expect(page.get_by_role("alert")).to_be_visible()
    audit.check("merge two projects")
    page.keyboard.press("Escape")
    open_project(page, app_url)
    page.get_by_label("I'm new to this project").check()
    audit.check("who are you")


def test_workspace_screens(audit: Audit, page: Page, app_url: str) -> None:
    page.goto(app_url)
    expect(page.get_by_role("button", name="Open project folder")).to_be_visible()
    for path in FILES:
        write_file(page, path, (PROJECT / path).read_text())
    open_project(page, app_url)
    page.get_by_label("Ana").check()
    page.get_by_role("button", name="Continue").click()
    expect(page.get_by_test_id("unit")).to_have_count(1)
    audit.check("one unit at a time")
    choose_layout(page, "table")
    expect(page.get_by_test_id("unit")).to_have_count(6)
    page.get_by_label("Select unit r1", exact=True).click()
    page.get_by_test_id("trash").locator("summary").click()
    audit.check("table")
    page.keyboard.press("/")
    page.keyboard.type("no")
    expect(page.get_by_test_id("match-count")).to_be_visible()
    audit.check("search")
    page.keyboard.press("Escape")

    open_picker(page)
    audit.check("code picker")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    for action in ["Edit…", "Merge into…", "Delete…"]:
        node_action(page, "Joy", action)
        expect(page.locator("[role=dialog], [role=alertdialog]")).to_be_visible()
        audit.check(action)
        page.keyboard.press("Escape")
        expect(page.locator("[role=dialog], [role=alertdialog]")).to_have_count(0)
    page.get_by_role("button", name="Actions for Joy").click()
    audit.check("code menu", "region")  # a menu floats outside the page's landmarks
    page.keyboard.press("Escape")

    page.get_by_role("button", name="Project info").click()
    page.get_by_role("button", name="Change…").click()
    editor = page.get_by_role("dialog")
    editor.get_by_label("Order").select_option("sorted")
    editor.get_by_label("Group by", exact=True).select_option("condition")
    editor.get_by_label("Codes in the data").select_option("condition")
    audit.check("setup editor")
    editor.get_by_label("Codes in the data").select_option("")
    editor.get_by_role("button", name="Save", exact=True).click()
    expect(editor).to_have_count(0)
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("stepper")).to_have_count(2)
    for layout in ["focus", "list"]:
        choose_layout(page, layout)
        audit.check(layout)
    page.get_by_role("button", name="Choose condition").click()
    expect(page.get_by_role("listbox", name="condition")).to_be_visible()
    audit.check("list of groups", "region")
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Only this condition").click()
    audit.check("within a group")
    page.get_by_role("button", name="Show all").click()
    with filter_menu(page) as menu:
        audit.check("filter menu, empty", "region")  # like a menu, outside the landmarks
        for button in ["A specific code", "A column value", "Flagged", "Disagreement"]:
            menu.get_by_role("button", name=button).click()
        audit.check("filter menu", "region")
        menu.get_by_role("button", name="Clear all").click()
        menu.get_by_role("button", name="No consensus").click()
    audit.check("filtered")
    page.get_by_role("button", name="Remove filter").click()

    page.get_by_test_id("unit").first.click(position={"x": 5, "y": 5})
    for side_by_side in [True, False]:
        columns = page.get_by_test_id("side-by-side")
        expect(columns).to_have_count(1 if side_by_side else 0)
        code(page, "Frustration").hover()
        expect(page.get_by_role("tooltip")).to_be_visible()
        audit.check(f"a code's description, side by side: {side_by_side}")
        page.get_by_role("button", name="Side by side").click()

    for screen in ["Compare", "Agreement", "Summary", "Project info"]:
        page.get_by_role("button", name=screen, exact=True).click()
        if screen == "Agreement":
            expect(page.get_by_test_id("agreement")).to_be_visible()
        audit.check(screen)
        page.get_by_role("button", name=screen, exact=True).click()
    page.get_by_role("button", name="Export", exact=True).click()
    expect(page.get_by_role("dialog")).to_be_visible()
    audit.check("export")
    page.keyboard.press("Escape")

    write_file(page, "coders/bo-0002.json", "{ damaged")
    sync_now(page)
    expect(page.get_by_test_id("banner-file")).to_be_visible(timeout=10_000)
    audit.check("banner")
    write_file(page, "coders/ana-0001.json", "{ damaged")
    sync_now(page)
    blocked = page.get_by_role("alertdialog")
    expect(blocked).to_be_visible(timeout=10_000)
    audit.check("saving blocked")
    # Keyboard focus is in the message, and stays there until it is answered.
    for _ in range(3):
        assert blocked.evaluate("(d) => d.contains(document.activeElement)")
        page.keyboard.press("Tab")
    page.keyboard.press("Escape")
    expect(blocked).to_be_visible()
    blocked.get_by_role("button", name="Continue in this tab").press("Enter")
    expect(blocked).to_have_count(0)
    audit.check("saving blocked, acknowledged")


def test_codebooks(audit: Audit, page: Page, app_url: str) -> None:
    """The Codebooks screen, a merge with a conflict, and codings waiting for review."""
    create_project(page, app_url)
    for name in ["Joy", "Fear"]:
        add_node(page, "code", name)
    page.get_by_test_id("unit").first.click(position={"x": 60, "y": 5})
    code(page, "Fear").click()
    codebooks = page.get_by_role("button", name="Codebooks", exact=True)
    codebooks.click()
    audit.check("codebooks, one")
    page.get_by_role("button", name="New codebook…").click()
    expect(page.get_by_role("dialog")).to_be_visible()
    audit.check("new codebook")
    page.get_by_role("dialog").get_by_label("Name").fill("Second")
    page.get_by_role("dialog").get_by_label("Code with it from now on").uncheck()
    page.get_by_role("button", name="Make it").click()
    expect(page.get_by_role("dialog")).to_have_count(0)

    # Both rename Joy, and the copy deletes Fear.
    page.get_by_test_id("codebook").filter(has_text="Second").get_by_role(
        "button", name="Edit", exact=True
    ).click()
    expect(page.get_by_test_id("editing-other")).to_be_visible()
    audit.check("editing another codebook")
    for book, name in [("Second", "Delight"), (None, "Glee")]:
        if book is None:
            page.get_by_role("button", name="Back to your codebook").click()
        else:
            node_action(page, "Fear", "Delete…")
            page.get_by_role("dialog").get_by_role("button", name="Delete").click()
            expect(page.get_by_role("dialog")).to_have_count(0)
        node_action(page, "Joy", "Edit…")
        page.get_by_label("Name", exact=True).fill(name)
        page.get_by_role("button", name="Save").click()
        expect(page.get_by_role("dialog")).to_have_count(0)
    codebooks.click()
    expect(page.get_by_test_id("conflict")).to_have_count(1)
    page.get_by_test_id("conflict").get_by_label("Write it:").check()
    audit.check("codebooks, two")

    page.get_by_test_id("codebook").filter(has_text="Second").get_by_role(
        "button", name="Code with this"
    ).click()
    codebooks.click()
    expect(page.get_by_test_id("outdated")).to_be_visible()
    expect(page.get_by_test_id("outdated-count")).to_be_visible()
    audit.check("waiting for review")


def test_code_renderers(audit: Audit, page: Page, app_url: str) -> None:
    create_project(page, app_url, fixture="snapshots.csv", units=6)
    for renderer in ["code", "diff-prev"]:
        show_code(page, renderer, "python")
        expect(page.get_by_test_id("unit").locator("span[style*=--light]").first).to_be_visible()
        audit.check(renderer)


def test_featured_text(audit: Audit, page: Page, app_url: str) -> None:
    create_project(page, app_url, layout="focus")
    with changed_setup(page) as editor:
        editor.get_by_label("Renderer 3").select_option("featured")
    expect(page.get_by_test_id("featured")).to_be_visible()
    audit.check("featured text")


def settings(page: Page) -> Locator:
    page.get_by_role("button", name="Settings").click()
    dialog = page.get_by_role("dialog", name="Settings")
    expect(dialog).to_be_visible()
    return dialog


def token(page: Page, name: str) -> str:
    return page.evaluate(
        "(name) => getComputedStyle(document.documentElement).getPropertyValue(name)", f"--{name}"
    )


def test_light_or_dark_can_be_chosen_and_is_remembered(page: Page, app_url: str) -> None:
    dark = "document.documentElement.classList.contains('dark')"
    page.emulate_media(color_scheme="light")
    page.goto(app_url)
    choice = settings(page).get_by_label("Appearance")
    expect(choice).to_have_value("system")
    assert page.evaluate(dark) is False
    page.emulate_media(color_scheme="dark")
    expect(page.locator("html")).to_have_class("dark")
    choice.select_option("light")
    assert page.evaluate(dark) is False
    page.reload()
    expect(settings(page).get_by_label("Appearance")).to_have_value("light")
    assert page.evaluate(dark) is False
    choice.select_option("system")
    assert page.evaluate(dark) is True


def test_the_colors_can_be_chosen_and_are_remembered(page: Page, app_url: str) -> None:
    page.emulate_media(color_scheme="dark")
    page.goto(app_url)
    expect(page.locator("body")).to_have_css("background-color", "rgb(34, 40, 49)")
    dialog = settings(page)
    sand = dialog.get_by_role("button", name="Slate and sand")
    expect(sand).to_have_attribute("aria-pressed", "true")
    dialog.get_by_role("button", name="Neutral").click()
    expect(sand).to_have_attribute("aria-pressed", "false")
    expect(page.locator("body")).to_have_css("background-color", "rgb(10, 10, 10)")
    dialog.get_by_role("button", name="Orange").click()
    done = dialog.get_by_role("button", name="Done")
    expect(done).to_have_css("background-color", "rgb(249, 115, 22)")

    # One's own: nothing changes until there are four colors.
    own = dialog.get_by_label("Or any four colors")
    own.fill("#DBE2EF, #112D4E")
    expect(dialog).to_contain_text("Four colors are needed")
    assert token(page, "background") == "#0a0a0a"
    own.fill("#DBE2EF, #112D4E, #3F72AF, #F9F7F7")
    expect(dialog).not_to_contain_text("Four colors are needed")
    assert token(page, "background") == "#112d4e"
    dialog.get_by_label("Any color").fill("#ffcc00")
    expect(done).to_have_css("background-color", "rgb(255, 204, 0)")
    done.click()

    # Remembered, and followed by other tabs.
    page.reload()
    assert (token(page, "background"), token(page, "primary")) == ("#112d4e", "#ffcc00")
    other = page.context.new_page()
    other.goto(app_url)
    settings(other).get_by_role("button", name="Plum").click()
    expect(page.locator("html")).to_have_attribute("style", re.compile("--background: #352f44"))


def test_every_theme(audit: Audit, page: Page, app_url: str) -> None:
    """What the other tests show in the usual colors, at its busiest, in all the others."""
    page.goto(app_url)
    expect(page.get_by_role("button", name="Open project folder")).to_be_visible()
    for path in FILES:
        write_file(page, path, (PROJECT / path).read_text())
    open_project(page, app_url)
    page.get_by_label("Ana").check()
    page.get_by_role("button", name="Continue").click()
    page.get_by_test_id("unit").first.click(position={"x": 5, "y": 5})
    for theme in ["Slate and sand", "Neutral", "Forest", "Ocean", "Plum"]:
        dialog = settings(page)
        dialog.get_by_role("button", name=theme).click()
        audit.check(f"{theme}: settings")
        dialog.get_by_role("button", name="Done").click()
        expect(dialog).to_have_count(0)
        audit.check(f"{theme}: workspace")
        for screen in ["Compare", "Project info"]:
            page.get_by_role("button", name=screen, exact=True).click()
            audit.check(f"{theme}: {screen}")
            page.get_by_role("button", name=screen, exact=True).click()


def test_a_project_from_an_earlier_version(audit: Audit, page: Page, app_url: str) -> None:
    root = ROOT / "crates/core/tests/fixtures/compat/1.x/project"
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w") as z:
        for path in sorted(root.rglob("*")):
            if path.is_file():
                z.write(path, str(path.relative_to(root)))
    page.goto(app_url)
    page.set_input_files(
        "#project-bundle",
        {"name": "old.zip", "mimeType": "application/zip", "buffer": made.getvalue()},
    )
    expect(page.get_by_test_id("conversion-notice")).to_be_visible()
    audit.check("made with an earlier version")
    page.get_by_role("button", name="Open and convert").click()
    page.get_by_label("Eve").check()
    page.get_by_role("button", name="Continue").click()
    page.get_by_role("button", name="Project info").click()
    expect(page.get_by_test_id("backups")).to_be_visible()
    audit.check("project info with files kept from an earlier version")
