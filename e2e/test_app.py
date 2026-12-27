"""The app as a whole."""

import pytest
from playwright.sync_api import Page, expect


def test_shows_core_version(page: Page, app_url: str, core_version: str) -> None:
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_have_text(core_version)


@pytest.mark.only_browser("webkit")
@pytest.mark.real_storage
def test_says_so_when_a_browser_can_keep_no_projects(page: Page, app_url: str) -> None:
    """Playwright's WebKit has no private storage."""
    page.goto(app_url)
    expect(page.get_by_text("This browser cannot keep projects")).to_be_visible()
    expect(page.get_by_role("button", name="New project")).to_have_count(0)
