"""Steps in the merge viewer (SPEC §3.8), shared by the end-to-end tests."""

from playwright.sync_api import Locator, Page, expect


def counts(page: Page, text: str) -> None:
    expect(page.get_by_test_id("merge-counts")).to_have_text(text)


def show(page: Page, kind: str) -> None:
    kinds = page.get_by_role("navigation", name="Changes")
    kinds.get_by_role("button", name=kind).click()
    expect(kinds.locator("[aria-current=true]")).to_contain_text(kind)


def listed(page: Page) -> list[tuple[str, str]]:
    """What the changes in the list are about, and what becomes of them."""
    expect(page.get_by_test_id("merge-list")).to_be_visible()
    read = "els => els.map(e => [e.dataset.about, e.dataset.outcome])"
    return [(about, what) for about, what in page.get_by_test_id("merge-item").evaluate_all(read)]


def item(page: Page, text: str) -> Locator:
    return page.get_by_test_id("merge-item").filter(has_text=text)


def shown(page: Page) -> Locator:
    """The change that is shown in full."""
    return page.get_by_test_id("merge-detail")
