"""The app as a whole."""

from playwright.sync_api import Page, expect


def test_shows_core_version(page: Page, app_url: str, core_version: str) -> None:
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_have_text(core_version)
