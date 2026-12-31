"""Steps for projects made from a table, and for adding the units of another one (SPEC §2.7),
shared by the end-to-end tests."""

from playwright.sync_api import FilePayload, Locator, Page, expect

from helpers import screen

FIRST = "id,text\na,one\nb,two\n"


def table(content: str, name: str = "more.csv") -> FilePayload:
    return {"name": name, "mimeType": "text/csv", "buffer": content.encode()}


def start(page: Page, app_url: str, content: str = FIRST, ids: str | None = "id") -> None:
    """Makes a project from a table, as Ana."""
    page.goto(app_url)
    page.get_by_role("button", name="New project").click()
    page.set_input_files("#source-file", table(content, "study.csv"))
    if ids is not None:
        page.get_by_label(ids, exact=True).check()
    page.get_by_label("Layout").select_option("table")
    page.get_by_label("Your name").fill("Ana")
    page.get_by_role("button", name="Create project").click()
    page.get_by_role("button", name="Later").click()
    expect(page.get_by_test_id("unit").first).to_be_visible()


def choose(page: Page, content: str) -> Locator:
    """Chooses a file whose units are to be added. Returns what the app says about them."""
    screen(page, "Project info")
    page.get_by_role("button", name="Add units from a file…").click()
    page.set_input_files("#source-file", table(content))
    found = page.get_by_test_id("found").get_by_role("listitem")
    expect(found.first).to_be_visible()
    return found


def added(page: Page, text: str) -> None:
    expect(page.get_by_test_id("added")).to_contain_text(text)
