"""The browser enforces the app's Content-Security-Policy (SECURITY.md §6.1–§6.3). Every
other end-to-end test fails on a violation; these try to cause one."""

from collections.abc import Iterator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread

import pytest
from playwright.sync_api import Page, expect

from helpers import create_project

# Each tries something the policy forbids; with the directive that refuses it. Strings of HTML or
# code, and the address of a script, are refused by Trusted Types before anything else.
TT = "require-trusted-types-for"
ATTEMPTS: dict[str, tuple[str, str]] = {
    "a request": ("fetch(ELSEWHERE).catch(() => {})", "connect-src"),
    "a beacon": ("navigator.sendBeacon(ELSEWHERE, 'x')", "connect-src"),
    "an image": ("document.body.append(Object.assign(new Image(), { src: ELSEWHERE }))", "img-src"),
    "a picture made here": (
        """document.body.append(Object.assign(new Image(),
             { src: URL.createObjectURL(new Blob(["<svg/>"], { type: "image/svg+xml" })) }))""",
        "img-src",
    ),
    "a script of another origin": (
        """{ const s = document.createElement("script"); s.async = true;
             s.setAttribute("src", ELSEWHERE); document.head.append(s); }""",
        TT,
    ),
    "a style sheet of another origin": (
        """document.head.append(Object.assign(document.createElement("link"),
             { rel: "stylesheet", href: ELSEWHERE }))""",
        "style-src-elem",
    ),
    "a frame": (
        """document.body.append(Object.assign(document.createElement("iframe"),
             { src: ELSEWHERE }))""",
        "frame-src",
    ),
    "a form": (
        """{ const f = Object.assign(document.createElement("form"),
             { action: ELSEWHERE, method: "post" }); document.body.append(f); f.submit(); }""",
        "form-action",
    ),
    "a base address": (
        """document.head.append(Object.assign(document.createElement("base"),
             { href: ELSEWHERE }))""",
        "base-uri",
    ),
    "an inline script": (
        """{ const s = document.createElement("script"); s.textContent = "window.__ran = true";
             document.head.append(s); }""",
        TT,
    ),
    "an inline event handler": (
        """{ const b = document.createElement("button");
             b.setAttribute("onclick", "window.__ran = true"); b.click(); }""",
        TT,
    ),
    "eval": ("(0, eval)('window.__ran = true')", TT),
    "new Function": ("new Function('window.__ran = true')()", TT),
    "innerHTML": ("document.createElement('div').innerHTML = '<b>x</b>'", TT),
    "outerHTML": (
        "document.body.appendChild(document.createElement('div')).outerHTML = '<b>x</b>'",
        TT,
    ),
    "insertAdjacentHTML": ("document.body.insertAdjacentHTML('beforeend', '<b>x</b>')", TT),
    "document.write": ("document.write('<b>x</b>')", TT),
    "createContextualFragment": (
        "document.createRange().createContextualFragment('<b>x</b>')",
        TT,
    ),
    "parseFromString": ("new DOMParser().parseFromString('<b>x</b>', 'text/html')", TT),
}

ATTACK = """async ([attempt, ELSEWHERE]) => {
  const refused = [];
  const listen = (e) => refused.push(e.effectiveDirective);
  document.addEventListener("securitypolicyviolation", listen);
  // Browsers lift the policy for what a debugger runs, as Playwright runs this. Not for what a
  // timer runs later.
  await new Promise((r) => setTimeout(r));
  let threw = false;
  try { await ATTEMPTS[attempt](ELSEWHERE); } catch { threw = true; }
  // A browser tells of it a moment later.
  for (let i = 0; i < 100 && refused.length === 0 && !(threw && i > 20); i++)
    await new Promise((r) => setTimeout(r, 20));
  document.removeEventListener("securitypolicyviolation", listen);
  return { refused, threw, ran: window.__ran === true };
}""".replace(
    "ATTEMPTS[attempt](ELSEWHERE)",
    "({"
    + ",".join(f"{name!r}: async (ELSEWHERE) => {{ {js}; }}" for name, (js, _) in ATTEMPTS.items())
    + "})[attempt](ELSEWHERE)",
)


@pytest.fixture
def elsewhere() -> Iterator[tuple[str, list[str]]]:
    """Another origin, which does answer, and what it was asked for."""
    asked: list[str] = []

    class Handler(BaseHTTPRequestHandler):
        def _answer(self) -> None:
            asked.append(f"{self.command} {self.path}")
            self.send_response(200)
            self.send_header("Access-Control-Allow-Origin", "*")
            self.send_header("Content-Length", "0")
            self.end_headers()

        do_GET = do_POST = _answer  # noqa: N815

        def log_message(self, format: str, *args: object) -> None:
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/attack", asked
    finally:
        server.shutdown()
        server.server_close()


@pytest.fixture
def attacked(page: Page, app_url: str) -> Page:
    page.goto(app_url)
    expect(page.get_by_test_id("core-version")).to_be_visible()
    return page


@pytest.mark.parametrize("attempt", ATTEMPTS)
@pytest.mark.expects_violations
def test_the_policy_refuses(attacked: Page, elsewhere: tuple[str, list[str]], attempt: str) -> None:
    address, asked = elsewhere
    result = attacked.evaluate(ATTACK, [attempt, address])
    assert (set(result["refused"]), result["ran"]) == ({ATTEMPTS[attempt][1]}, False)
    assert asked == []


@pytest.mark.expects_violations
def test_the_other_origin_would_answer(page: Page, elsewhere: tuple[str, list[str]]) -> None:
    """Without the policy: what the tests above say is not that nobody was there."""
    address, asked = elsewhere
    page.goto(address)
    assert page.evaluate("async (to) => (await fetch(to)).status", address) == 200
    assert "GET /attack" in asked


@pytest.mark.expects_violations
def test_the_default_policy_passes_one_kind_of_string(attacked: Page) -> None:
    """The cursor rule of paneforge in a <style>, and no other (web/src/lib/trusted-types.ts);
    nobody can make another policy."""
    passes = attacked.evaluate(
        """() => {
          const tries = {
            cursor: () => {
              document.createElement("style").innerHTML = "*{cursor: ew-resize!important;}";
            },
            style: () => { document.createElement("style").innerHTML = "*{color: red}"; },
            policy: () => trustedTypes.createPolicy("another", { createHTML: (s) => s }),
            again: () => trustedTypes.createPolicy("default", { createHTML: (s) => s }),
          };
          return Object.entries(tries).filter(([, run]) => {
            try { run(); return true; } catch { return false; }
          }).map(([name]) => name);
        }"""
    )
    assert passes == ["cursor"]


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
