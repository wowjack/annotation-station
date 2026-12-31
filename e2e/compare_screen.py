"""Steps on the Compare screen (SPEC §7), shared by the end-to-end tests."""

from playwright.sync_api import Locator, Page, expect

from helpers import texts


def compare(page: Page, units: str | None = None, show: str | None = None) -> None:
    """Opens Compare if it is closed, and sets its choices."""
    button = page.get_by_role("button", name="Compare", exact=True)
    if button.get_attribute("aria-pressed") == "false":
        button.click()
    if units:
        page.get_by_label("Units", exact=True).select_option(units)
    if show:
        page.get_by_label("Show", exact=True).select_option(show)


def rows(page: Page) -> list[str]:
    return page.get_by_test_id("compare-row").evaluate_all("els => els.map(e => e.dataset.unit)")


def row(page: Page, unit: str) -> Locator:
    return page.locator(f"[data-testid=compare-row][data-unit='{unit}']")


def consensus(page: Page, unit: str) -> list[str]:
    return texts(row(page, unit).get_by_test_id("consensus").get_by_test_id("chip"))


def count(page: Page, text: str) -> None:
    expect(page.get_by_test_id("compare-count")).to_have_text(text)
