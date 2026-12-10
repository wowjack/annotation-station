"""The browser enforces the app's Content-Security-Policy (SECURITY.md §6.1–§6.3). Every
other end-to-end test fails on a violation; these try to cause one."""

import pytest
from playwright.sync_api import Page, expect

from helpers import create_project

# Each tries something the policy forbids and says whether it got through.
ATTEMPTS = {
    "a request to another origin": """async () => {
      try { await fetch("https://example.invalid/"); return true; } catch { return false; }
    }""",
    "an inline script": """async () => {
      const s = document.createElement("script");
      try { s.textContent = "window.__ran = true"; document.head.append(s); } catch {}
      return window.__ran === true;
    }""",
    "an inline event handler": """async () => {
      const b = document.createElement("button");
      try { b.setAttribute("onclick", "window.__ran = true"); b.click(); } catch {}
      return window.__ran === true;
    }""",
}
TRUSTED_TYPES = """() => {
  const tries = {
    innerHTML: () => { document.createElement("div").innerHTML = "<b>x</b>"; },
    insertAdjacentHTML: () => document.body.insertAdjacentHTML("beforeend", "<b>x</b>"),
    policy: () => trustedTypes.createPolicy("another", { createHTML: (s) => s }),
  };
  return Object.entries(tries).filter(([, run]) => {
    try { run(); return true; } catch { return false; }
  }).map(([name]) => name);
}"""


@pytest.fixture
def attacked(page: Page, app_url: str):
    """A page on which violations are expected, so conftest must not see them."""
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_be_visible()
    yield page
    page.goto("about:blank")


@pytest.mark.parametrize("attempt", ATTEMPTS)
@pytest.mark.expects_violations
def test_the_policy_refuses(attacked: Page, attempt: str) -> None:
    assert attacked.evaluate(ATTEMPTS[attempt]) is False


@pytest.mark.expects_violations
def test_html_from_strings_is_refused(attacked: Page) -> None:
    if not attacked.evaluate("'trustedTypes' in window"):
        pytest.skip("this browser has no Trusted Types")
    assert attacked.evaluate(TRUSTED_TYPES) == []


@pytest.mark.only_browser("chromium")
@pytest.mark.usefixtures("fake_folder")
def test_dragging_a_panel_violates_nothing(page: Page, app_url: str) -> None:
    """paneforge writes a cursor rule into a <style>: the one string the default policy
    passes (web/src/lib/trusted-types.ts)."""
    create_project(page, app_url)
    handle = page.locator("[data-slot=resizable-handle]")
    before = handle.bounding_box()
    assert before
    x, y = before["x"] + before["width"] / 2, before["y"] + before["height"] / 2
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x - 120, y, steps=5)
    assert page.evaluate("getComputedStyle(document.body).cursor") == "ew-resize"
    page.mouse.up()
    after = handle.bounding_box()
    assert after
    assert before["x"] - after["x"] > 100
