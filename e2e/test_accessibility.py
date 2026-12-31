"""Every screen, in the light and the dark theme, passes axe-core's WCAG 2.1 A and AA rules
(labels, roles, names, contrast) and works by keyboard. Automated rules find
only part of what can be wrong; TESTING.md says what else to try by hand."""

import json
import re
from collections.abc import Callable
from pathlib import Path
from typing import Literal

import pytest
from playwright.sync_api import Locator, Page, expect

from adding_units import added, choose, start
from helpers import (
    FAILING_WRITES,
    FIXTURES,
    add_node,
    agree,
    apply,
    attribute,
    bring_in,
    changed_setup,
    choose_coder,
    choose_layout,
    code,
    create_project,
    delete,
    edit,
    filter_menu,
    finish_merge,
    fixture_files,
    independently,
    leave,
    node_action,
    open_export,
    open_fixture,
    open_merge,
    open_picker,
    project_file,
    saved,
    screen,
    show_code,
    switch_to,
    take_up,
    zipped,
    zipped_fixture,
)
from merge_screen import DAMAGE, show

ROOT = Path(__file__).parents[1]
AXE = (ROOT / "web/node_modules/axe-core/axe.min.js").read_text()
TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "best-practice"]

# Colors in the middle of a fade are not the ones to judge: everything goes to its end. What was
# just opened begins to fade in a frame or two later.
SETTLE = """async () => {
  const fading = () => document.getAnimations().filter(
    (a) => a.playState !== "finished" && a.effect.getTiming().iterations !== Infinity);
  for (let i = 0; i < 3; i++) await new Promise((done) => requestAnimationFrame(done));
  for (let left = 100; fading().length > 0; left--) {
    if (left === 0) throw new Error("the animations never end");
    for (const animation of fading()) animation.finish();
    await new Promise((done) => requestAnimationFrame(done));
  }
}"""
# What floats beside its button, a menu or a popover, is outside the page's landmarks on purpose.
# Anything else that is outside them is a violation, also while such a thing is open.
RUN = """async (tags) => (await axe.run(document, { runOnly: tags })).violations.flatMap((v) =>
  v.nodes
    .filter((n) => v.id !== "region" ||
      !document.querySelector(n.target[0])?.closest("[data-bits-floating-content-wrapper]"))
    .map((n) => `${v.id}: ${n.target.join(" ")}\n    ${n.any.concat(n.all, n.none)
      .map((c) => c.message).join("; ")}`))"""


class Audit:
    """Runs axe on each screen and reports every violation at the end."""

    def __init__(self, page: Page) -> None:
        self.page = page
        self.found: list[str] = []

    def check(self, screen: str) -> None:
        # A menu that something was chosen from can still be about to go.
        expect(self.page.locator("[role=menu][data-state=closed]")).to_have_count(0)
        self.page.evaluate(SETTLE)
        if not self.page.evaluate("'axe' in window"):  # it is there until another page loads
            self.page.evaluate(AXE)
        self.found += [f"[{screen}] {v}" for v in self.page.evaluate(RUN, TAGS)]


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
    # Its buttons fade in once the projects are listed.
    expect(page.get_by_role("button", name="Open project (.zip)")).to_be_enabled()
    audit.check("home")
    page.get_by_role("button", name="New project").click()
    audit.check("new project")
    page.set_input_files("#source-file", FIXTURES / "responses.csv")
    expect(page.get_by_test_id("preview-total")).to_be_visible()
    audit.check("new project, with a file")
    create_project(page, app_url, "Alex")
    leave(page)
    expect(page.get_by_role("list", name="Coders of reflections")).to_be_visible()
    audit.check("home with a project")
    open_fixture(page, app_url)
    open_export(page)
    expect(page.get_by_test_id("download-status")).to_be_visible()
    audit.check("export")
    page.keyboard.press("Escape")
    leave(page)
    expect(page.get_by_test_id("progress")).to_have_count(2)
    audit.check("home with two projects")
    page.get_by_role("button", name="Open reflections").click()
    page.get_by_label("I'm new to this project").check()
    audit.check("who are you")


def test_adding_units(audit: Audit, page: Page, app_url: str) -> None:
    # The first row is there under another id. Without ids, a row with other values is a new one.
    start(page, app_url, "id,text\na,one\n", ids=None)
    choose(page, "id,text\na,one\nb,two\n")
    page.get_by_label("id", exact=True).check()
    page.get_by_label("Yes, do not add them again").check()
    audit.check("new units and a repeated one")
    page.get_by_role("button", name="Add 1 unit", exact=True).click()
    added(page, "1 unit was added")
    screen(page, "Project info")
    choose(page, "id,text\nb,two and more\n")
    expect(page.get_by_test_id("changed").locator("mark")).to_be_visible()
    audit.check("a unit with other values")


def test_workspace_screens(audit: Audit, page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    expect(page.get_by_test_id("unit")).to_have_count(1)
    audit.check("one unit at a time")
    flag = page.get_by_role("button", name="Flag", exact=True)
    flag.click()
    expect(flag).to_have_attribute("aria-pressed", "true")
    audit.check("a flagged unit")
    flag.click()
    expect(flag).to_have_attribute("aria-pressed", "false")
    choose_layout(page, "table")
    expect(page.get_by_test_id("unit")).to_have_count(7)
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
    audit.check("code menu")
    page.get_by_role("menuitem", name="Comments…").click()
    expect(page.get_by_test_id("code-comments").get_by_role("textbox")).to_be_focused()
    page.keyboard.type("Or [[Frustration]]?")
    page.keyboard.press("Control+Enter")
    expect(page.get_by_test_id("code-comments").get_by_test_id("comment")).to_have_count(1)
    audit.check("comments on a code")
    page.get_by_role("button", name="Close the comments").click()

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
    audit.check("list of groups")
    page.keyboard.press("Escape")
    page.get_by_role("button", name="Only this condition").click()
    audit.check("within a group")
    page.get_by_role("button", name="Show all").click()
    with filter_menu(page) as menu:
        audit.check("filter menu, empty")
        for button in ["A specific code", "A column value", "Flagged", "Disagreement"]:
            menu.get_by_role("button", name=button).click()
        audit.check("filter menu")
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

    for panel in ["Compare", "Agreement", "Summary", "Project info"]:
        page.get_by_role("button", name=panel, exact=True).click()
        if panel == "Agreement":
            expect(page.get_by_test_id("agreement")).to_be_visible()
        audit.check(panel)
        page.get_by_role("button", name=panel, exact=True).click()
    open_export(page)
    audit.check("export")
    page.keyboard.press("Escape")


def test_merging(audit: Audit, page: Page, new_browser: Callable[[], Page], app_url: str) -> None:
    """The merge viewer with each kind of change, what comes after, and what can go wrong."""
    bo = new_browser()
    for browser, name in [(page, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
        edit(browser, "Joy", "Description", f"What {name} calls joy")
        add_node(browser, "code", "Calm", inside="Affect" if name == "Bo" else None)
        apply(browser, "Joy" if name == "Bo" else "Frustration", "r6")
        agree(browser, "r6", name)
    node_action(bo, "Joy", "Comments…")
    bo.keyboard.type("What is joy?")
    bo.keyboard.press("Control+Enter")
    edit(bo, "Process", "Name", "Course")
    delete(bo, "=1+1")
    bo.locator("[data-testid=unit][data-unit=r5]").click(position={"x": 60, "y": 5})
    bo.keyboard.press("n")
    bo.keyboard.type("In French")
    bo.keyboard.press("Control+Enter")
    bo.keyboard.press("Escape")
    expect(bo.get_by_role("dialog")).to_have_count(0)
    with changed_setup(bo) as editor:
        editor.get_by_label("Order").select_option("sorted")

    open_merge(page)
    audit.check("merge")
    take_up(page, project_file(bo))
    expect(page.get_by_test_id("merge-counts")).to_contain_text("to decide")
    audit.check("merge, to decide")
    items = page.get_by_test_id("merge-item")
    for kind in ["Everything", "Project", "Codebooks", "Codings", "Consensus", "Comments"]:
        show(page, kind)
        audit.check(f"merge, {kind}")
    show(page, "To decide")
    for i in range(items.count()):
        items.nth(i).click()
        page.get_by_test_id("merge-detail").get_by_role("radio").first.check()
        audit.check(f"merge, decided {i}")
    page.get_by_role("button", name="Discard…").click()
    audit.check("discarding a file")
    page.get_by_role("dialog").get_by_role("button", name="Cancel").click()
    # Neither the decisions nor the merge can be stored.
    page.evaluate(FAILING_WRITES)
    page.keyboard.press("l")
    expect(page.get_by_role("alert")).to_contain_text("could not be stored")
    page.get_by_role("main").get_by_role("button", name="Merge", exact=True).click()
    expect(page.get_by_test_id("merge-error")).to_be_visible()
    audit.check("merge, not stored")
    page.evaluate("window.__failWrites = false")
    finish_merge(page, "came in")
    audit.check("merged")
    page.get_by_role("button", name="Undo this merge…").click()
    audit.check("undoing a merge")
    page.get_by_role("dialog").get_by_role("button", name="Cancel").click()

    page.get_by_role("button", name="Re-check").click()
    expect(page.get_by_test_id("recheck")).to_be_visible()
    audit.check("to re-check")
    page.get_by_role("button", name="What changed…").click()
    expect(page.get_by_test_id("what-changed")).to_be_visible()
    audit.check("what changed")
    page.get_by_role("dialog").get_by_role("button", name="All are still right").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    audit.check("still right")

    # Or the banner comes, and moves the page, while the button is being clicked.
    saved(page)
    page.evaluate(FAILING_WRITES)
    add_node(page, "code", "Relief")
    expect(page.get_by_test_id("banner-not-saved")).to_be_visible()
    audit.check("not saved")


def test_left_out(audit: Audit, page: Page, app_url: str) -> None:
    """Asking before something is left out, the note and the list of it, and telling its coder."""
    open_fixture(page, app_url)
    page.get_by_role("button", name="Leave out…").click()
    audit.check("leave out a unit")
    page.get_by_role("dialog").get_by_role("button", name="Leave out").click()
    expect(page.get_by_test_id("unit")).to_have_attribute("data-unit", "r2")
    page.get_by_role("button", name="Compare", exact=True).click()
    page.get_by_role("button", name="Leave out Bo's for unit r2").click()
    audit.check("compare, with something left out")
    page.get_by_role("button", name="Show what is left out").click()
    expect(page.get_by_test_id("left-out")).to_have_count(2)
    audit.check("project info, with something left out")
    switch_to(page, "Bo")
    expect(page.get_by_test_id("own-left-out")).to_be_visible()
    audit.check("one's own codes left out")


def test_coding_independently(
    audit: Audit, page: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    open_fixture(page, app_url, "Bo")
    choose_layout(page, "table")
    independently(page)
    screen(page, "Project info")
    audit.check("the setting")
    screen(page, "Project info")
    apply(page, "Joy", "r2")
    for layout in ["table", "list", "focus"]:
        choose_layout(page, layout)
        audit.check(f"independently, {layout}")
    with filter_menu(page):
        audit.check("independently, filter menu")
    screen(page, "Compare")
    expect(page.get_by_test_id("not-listed")).to_be_visible()
    audit.check("independently, compare")
    page.get_by_role("button", name="1 comment on unit r4").click()
    expect(page.get_by_role("dialog").get_by_test_id("comment-text")).to_be_visible()
    audit.check("compare, comments")
    page.keyboard.press("Escape")

    ana = new_browser()
    open_fixture(ana, app_url, "Ana")
    choose_layout(ana, "table")
    apply(ana, "Joy", "r6")
    take_up(page, project_file(ana))
    expect(page.get_by_test_id("merge-withheld")).to_be_visible()
    audit.check("merge, withheld")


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

    second = page.get_by_test_id("codebook").filter(has_text="Second")
    second.get_by_role("button", name="Delete…").click()
    expect(page.get_by_role("dialog")).to_be_visible()
    audit.check("deleting a codebook")
    page.get_by_role("dialog").get_by_role("button", name="Delete").click()
    expect(page.get_by_test_id("deleted-codebook")).to_be_visible()
    audit.check("a deleted codebook")
    page.get_by_role("button", name="Restore Second").click()

    second.get_by_role("button", name="Code with this").click()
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
    expect(page.locator("body")).to_have_css("background-color", "rgb(31, 38, 48)")
    dialog = settings(page)
    usual = dialog.get_by_role("button", name="Slate and paper")
    expect(usual).to_have_attribute("aria-pressed", "true")
    dialog.get_by_role("button", name="Neutral").click()
    expect(usual).to_have_attribute("aria-pressed", "false")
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


@pytest.mark.parametrize("scheme", ["light", "dark"])
def test_what_is_chosen_is_tinted_also_under_the_pointer(
    page: Page, app_url: str, scheme: Literal["light", "dark"]
) -> None:
    page.emulate_media(color_scheme=scheme)
    open_fixture(page, app_url)
    choose_layout(page, "table")
    tint = "rgb({}, {}, {})".format(*bytes.fromhex(token(page, "accent")[1:]))
    row = page.locator("[data-testid=unit][data-unit=r2]")
    expect(row).not_to_have_css("background-color", tint)
    row.click(position={"x": 60, "y": 5})  # and the pointer stays there
    expect(row).to_have_css("background-color", tint)
    beside = page.get_by_role("button", name="Side by side")
    if beside.get_attribute("aria-pressed") != "true":
        beside.click()
    beside.hover()
    expect(beside).to_have_css("background-color", tint)
    beside.click()
    expect(beside).to_have_attribute("aria-pressed", "false")
    expect(beside).not_to_have_css("background-color", tint)


def test_every_theme(audit: Audit, page: Page, app_url: str) -> None:
    """What the other tests show in the usual colors, at its busiest, in all the others."""
    open_fixture(page, app_url)
    page.get_by_test_id("unit").first.click(position={"x": 5, "y": 5})
    for theme in ["Slate and sand", "Neutral", "Forest", "Ocean", "Plum"]:
        dialog = settings(page)
        dialog.get_by_role("button", name=theme).click()
        audit.check(f"{theme}: settings")
        dialog.get_by_role("button", name="Done").click()
        expect(dialog).to_have_count(0)
        audit.check(f"{theme}: workspace")
        for panel in ["Compare", "Project info"]:
            page.get_by_role("button", name=panel, exact=True).click()
            audit.check(f"{theme}: {panel}")
            page.get_by_role("button", name=panel, exact=True).click()


# Lets the core trap when the page says so, like a bug in it would.
TRAP = """(() => {
  const { instantiate, instantiateStreaming } = WebAssembly;
  const wrap = ({ instance, module }) => {
    const exports = {};
    for (const [name, value] of Object.entries(instance.exports))
      exports[name] = typeof value !== "function" ? value : (...given) => {
        if (window.__trap && !name.startsWith("__")) throw new WebAssembly.RuntimeError("a trap");
        return value(...given);
      };
    return { instance: { exports }, module };
  };
  WebAssembly.instantiateStreaming = async (...given) =>
    wrap(await instantiateStreaming(...given));
  WebAssembly.instantiate = async (...given) => wrap(await instantiate(...given));
})()"""


def summary(page: Page) -> None:
    page.get_by_role("button", name="Summary", exact=True).click()


def search(page: Page) -> None:
    page.get_by_label("Search", exact=True).fill("loop")


def add_code(page: Page) -> None:
    page.get_by_role("button", name="+ Code").click()
    page.get_by_label("Name", exact=True).fill("Fear")
    page.get_by_role("button", name="Create").click()


@pytest.mark.expects_violations  # the app logs why it stopped
@pytest.mark.skip_browser("webkit")  # its stand-in for storage does not survive a reload
@pytest.mark.parametrize("does", [summary, search, add_code])
def test_the_app_stops_when_the_core_does(
    audit: Audit, page: Page, app_url: str, does: Callable[[Page], None]
) -> None:
    page.add_init_script(TRAP)
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    saved(page)
    page.evaluate("window.__trap = true")
    does(page)
    stopped = page.get_by_role("alertdialog", name="Annotation Station stopped")
    expect(stopped).to_contain_text("a trap")
    audit.check("stopped")
    stopped.get_by_role("button", name="Reload").click()
    page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")
    expect(page.get_by_test_id("node")).to_have_count(1)


def test_what_is_said_about_the_project(audit: Audit, page: Page, app_url: str) -> None:
    """A clock that is ahead, and codes and groups that do not fit together."""
    files = fixture_files()
    ana, bo = (json.loads(files[f"coders/{who}.json"]) for who in ["ana-0001", "bo-0002"])
    later = page.evaluate("Date.now()") + 50 * 3_600_000
    nodes = ana["codebooks"]["b_0000000000"]["nodes"]
    nodes["g_0000000001"]["parent"] = {"t": later, "v": "g_0000000003"}
    nodes["c_0000000004"]["parent"] = {"t": later, "v": "g_0000000099"}
    nodes["c_0000000003"]["name"] = {"t": later, "v": "Joy"}
    moved = {"g_0000000003": {"parent": {"t": later + 1, "v": "g_0000000001"}}}
    bo["codebooks"] = {"b_0000000000": {"nodes": moved}}
    files["coders/ana-0001.json"] = json.dumps(ana).encode()
    files["coders/bo-0002.json"] = json.dumps(bo).encode()
    bring_in(page, app_url, zipped("study.zip", files))
    choose_coder(page, "Ana")
    expect(page.get_by_text("computer is about 50 hours ahead")).to_have_count(2)
    for problem in ["moved back", "no group", "unknown", "duplicate"]:
        expect(page.get_by_test_id("node").get_by_text(problem).first).to_be_visible()
    audit.check("clocks and problems in the codebook")


def test_dialogs_of_the_home_screen(audit: Audit, page: Page, app_url: str) -> None:
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", FIXTURES / "reflections.csv")
    page.get_by_label("Your name").fill("Alex")
    page.get_by_role("button", name="Create project").click()
    expect(page.get_by_role("dialog", name="Save the new project")).to_be_visible()
    audit.check("save the new project")
    page.get_by_role("button", name="Later").click()
    saved(page)
    leave(page)
    # Asking the page is what the browser does before the tab is closed.
    asks = "!window.dispatchEvent(new Event('beforeunload', { cancelable: true }))"
    expect(page.get_by_test_id("project")).to_contain_text("changes not downloaded")
    assert page.evaluate(asks) is True
    page.get_by_role("button", name="Remove reflections from this browser").click()
    expect(page.get_by_role("dialog").get_by_role("alert")).to_be_visible()
    audit.check("removing a project")
    with page.expect_download():
        page.get_by_role("button", name="Download the project").click()
    expect(page.get_by_test_id("project")).not_to_contain_text("changes not downloaded")
    assert page.evaluate(asks) is False

    # What is left when the browser is closed while a project is stored for the first time.
    page.evaluate("""async () => {
      const root = await navigator.storage.getDirectory();
      const projects = await root.getDirectoryHandle("projects");
      await projects.getDirectoryHandle("p_0000000009", { create: true });
    }""")
    open_fixture(page, app_url)
    leave(page)
    unfinished = page.get_by_test_id("project").filter(has_text="Unfinished copy (p_0000000009)")
    expect(unfinished).to_be_visible()
    expect(unfinished.get_by_role("button", name="Open")).to_have_count(0)
    audit.check("an unfinished copy")
    unfinished.get_by_role("button", name="Remove").click()
    page.get_by_role("dialog").get_by_role("button", name="Remove", exact=True).click()
    expect(unfinished).to_have_count(0)


def values(choice: Locator) -> list[str]:
    return choice.locator("option").evaluate_all("els => els.map(e => e.value)")


def test_more_than_one_codebook(audit: Audit, page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    screen(page, "Codebooks")
    first = page.get_by_test_id("codebook").first
    for button in ["Rename…", "Copy…"]:
        first.get_by_role("button", name=button).click()
        audit.check(f"codebook, {button}")
        page.get_by_role("dialog").get_by_role("button", name="Cancel").click()
        expect(page.get_by_role("dialog")).to_have_count(0)
    first.get_by_role("button", name="Copy…").click()
    page.get_by_role("button", name="Make it").click()
    expect(page.get_by_test_id("codebook")).to_have_count(2)
    page.get_by_label("From", exact=True).select_option(index=1)
    page.get_by_label("to", exact=True).select_option(index=1)
    audit.check("what changed, one codebook")
    for panel in ["Compare", "Agreement", "Summary"]:
        page.get_by_role("button", name=panel, exact=True).click()
        picker = page.get_by_label("Codebook", exact=True)
        # Nobody has coded with the copy: it says so, and the other one can be looked at.
        expect(page.get_by_test_id("elsewhere")).to_contain_text("made with other codebooks")
        audit.check(f"{panel}, nothing in this codebook")
        mine = attribute(picker.locator("option", has_text="(yours)"), "value")
        picker.select_option(value=[v for v in values(picker) if v != mine])
        audit.check(f"{panel}, another codebook")
        picker.select_option(value=mine)
        page.get_by_role("button", name=panel, exact=True).click()


def test_dialogs_of_the_workspace(audit: Audit, page: Page, app_url: str) -> None:
    open_fixture(page, app_url)
    node_action(page, "Joy", "Move to…")
    expect(page.get_by_role("dialog")).to_be_visible()
    audit.check("Move to…")
    page.keyboard.press("Escape")
    node_action(page, "Joy", "Edit…")
    page.get_by_label("Other color (#rrggbb)").fill("#12")
    audit.check("a color that is none")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    choose_layout(page, "table")
    apply(page, "Joy", "r6")
    switch_to(page, "Bo")
    apply(page, "Joy", "r6")
    page.get_by_role("button", name="Compare", exact=True).click()
    page.get_by_role("button", name="Accept unanimous").click()
    audit.check("accept unanimous")
    page.keyboard.press("Escape")
    expect(page.get_by_role("dialog")).to_have_count(0)
    dialog = settings(page)
    dialog.get_by_label("Or any four colors").fill("#123")
    expect(dialog).to_contain_text("Four colors are needed")
    audit.check("settings, colors that are none")


def test_what_there_is_to_say_about_files(
    audit: Audit, page: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    bo = new_browser()
    for browser, name in [(page, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
    take_up(page, zipped_fixture())
    expect(page.get_by_test_id("nothing-new")).to_be_visible()
    audit.check("nothing new")
    apply(bo, "Joy", "r6")
    take_up(page, project_file(bo))
    expect(page.get_by_test_id("merge-counts")).to_be_visible()
    apply(bo, "Joy", "r5")
    page.set_input_files("#merge-file", {**project_file(bo), "name": "second.zip"})
    expect(page.get_by_role("dialog", name="Merge second.zip instead?")).to_be_visible()
    audit.check("another file instead")
    page.get_by_role("button", name="Merge the new one").click()
    # Until then the note is that of the first file, and goes with it.
    expect(page.get_by_text("second.zip, saved")).to_be_visible()
    note = page.get_by_label("A note for Bo")
    note.evaluate("""(field) => {
      field.value = "bell \\u0007";
      field.dispatchEvent(new InputEvent("input", { bubbles: true }));
    }""")
    expect(page.get_by_text("This note is not kept")).to_be_visible()
    audit.check("a note that cannot be kept")
    leave(page)
    page.evaluate(DAMAGE)
    page.get_by_test_id("project").get_by_role("button", name="Open").click()
    choose_coder(page, "Ana")
    open_merge(page)
    expect(page.get_by_role("button", name="Discard the file")).to_be_visible()
    audit.check("a merge that cannot be read")
