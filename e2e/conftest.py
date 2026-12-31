"""Shared fixtures for the end-to-end tests.

The app is served from `web/dist` with `vite preview`; `just e2e` builds it first.

Every test fails if a page in its browser context logs an error, throws, violates the
Content-Security-Policy, or requests anything from another origin (SECURITY.md §6.2).
"""

import os
import socket
import subprocess
import tempfile
import time
import tomllib
import urllib.request
from collections.abc import Callable, Iterator
from contextlib import suppress
from pathlib import Path
from urllib.parse import urlsplit

import pytest
from playwright.sync_api import Browser, BrowserContext, Page, expect
from playwright.sync_api import Error as PlaywrightError

from helpers import choose_layout, open_fixture

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "web"
FAKE_OPFS = Path(__file__).parent / "fake_opfs.js"
BASE_PATH = "/annotation-station/"  # Vite's `base` (web/vite.config.ts)

# Many browsers share the machine, which can be a slow one. What does not happen fails all the same.
expect.set_options(timeout=15_000)

# Playwright injects init scripts itself, so the page's policy does not block this one. Each
# violation is told at once: what a page only remembers is gone when it is loaded anew or closed.
CSP_RECORDER = """
document.addEventListener("securitypolicyviolation", (e) => {
  window.__cspViolation(`${e.effectiveDirective} blocked ${e.blockedURI || "inline"}`);
});
"""


def _free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _serve() -> tuple[subprocess.Popen[bytes], str]:
    """Serves the built app; returns the server and the app's address."""
    if not (WEB / "dist" / "index.html").is_file():
        raise pytest.UsageError("web/dist is missing: run `just build`, or use `just e2e`")
    port = _free_port()
    # A file takes all that the server says; a pipe that nobody reads would fill up and stop it.
    with tempfile.TemporaryFile() as said:
        server = subprocess.Popen(
            [WEB / "node_modules/.bin/vite", "preview"]
            + ["--host", "127.0.0.1", "--port", str(port), "--strictPort"],
            cwd=WEB,
            stdout=subprocess.DEVNULL,
            stderr=said,
        )
        url = f"http://127.0.0.1:{port}{BASE_PATH}"
        deadline = time.monotonic() + 30
        while True:
            if server.poll() is not None:
                problem = f"exited with {server.returncode}"
                break
            try:
                with urllib.request.urlopen(url, timeout=1):
                    return server, url
            except OSError:
                if time.monotonic() > deadline:
                    _stop(server)
                    problem = "did not answer within 30 s"
                    break
                time.sleep(0.2)
        said.seek(0)
        raise pytest.UsageError(f"vite preview {problem}: {said.read().decode(errors='replace')}")


def _stop(server: subprocess.Popen[bytes]) -> None:
    server.terminate()
    try:
        server.wait(timeout=10)
    except subprocess.TimeoutExpired:
        server.kill()
        server.wait()


# When tests run in parallel (pytest-xdist), all workers use one server, which the process that
# hands out the tests runs: Vite serves a project once at a time.
SERVED = pytest.StashKey[tuple[subprocess.Popen[bytes], str]]()
# What the pages said when a test was found to have failed only after it had run.
SAID = pytest.StashKey[list[tuple[str, str]]]()


@pytest.hookimpl(optionalhook=True)
def pytest_configure_node(node) -> None:
    if SERVED not in node.config.stash:
        node.config.stash[SERVED] = _serve()
    node.workerinput["app_url"] = node.config.stash[SERVED][1]


def pytest_unconfigure(config: pytest.Config) -> None:
    if SERVED in config.stash:
        _stop(config.stash[SERVED][0])


def _texts(context: BrowserContext) -> list[tuple[str, str]]:
    """What the pages of the browser say, in all its contexts."""
    texts: list[tuple[str, str]] = []
    for page in [
        page for c in (context.browser.contexts if context.browser else []) for page in c.pages
    ]:
        with suppress(PlaywrightError):
            text = page.locator("body").inner_text(timeout=1_000)
            texts.append((f"Text of the page {page.url}", text))
    return texts


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    """Reports what the pages said when a test failed, which can be more than it asked for. After
    a teardown they are closed: whoever finds a problem there notes it before (`SAID`)."""
    report = yield
    if report.failed:
        context = getattr(item, "funcargs", {}).get("context")
        if report.when != "teardown" and context is not None:
            report.sections.extend(_texts(context))
        report.sections.extend(item.stash.get(SAID, []))
    return report


@pytest.fixture(scope="session")
def app_url(request: pytest.FixtureRequest) -> Iterator[str]:
    given = getattr(request.config, "workerinput", {}).get("app_url")
    if given:
        yield given
        return
    server, url = _serve()
    yield url
    _stop(server)


@pytest.fixture(scope="session")
def browser_type_launch_args(browser_type_launch_args: dict, browser_name: str) -> dict:
    """WebKit draws with the OpenGL driver of the development environment, in software, so that
    it does not depend on the machine's."""
    if browser_name != "webkit" or "E2E_EGL_DRIVER" not in os.environ:
        return browser_type_launch_args
    env = os.environ | {
        "__EGL_VENDOR_LIBRARY_FILENAMES": os.environ["E2E_EGL_DRIVER"],
        "LIBGL_ALWAYS_SOFTWARE": "true",
    }
    return browser_type_launch_args | {"env": env}


@pytest.fixture(scope="session")
def core_version() -> str:
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text())
    return cargo["workspace"]["package"]["version"]


def _keep_projects(context: BrowserContext, browser_name: str) -> None:
    """Lets a browser keep projects: Playwright's WebKit needs a stand-in for its storage."""
    if browser_name == "webkit":
        context.add_init_script(path=FAKE_OPFS)


def _watch(context: BrowserContext, app_url: str) -> Callable[[], list[str]]:
    """Notes what no page may do; the result gives what the pages of `context` did of it."""
    app = urlsplit(app_url)
    problems: list[str] = []

    def on_request(request) -> None:
        url = urlsplit(request.url)
        own = (url.scheme, url.netloc) == (app.scheme, app.netloc)
        if url.scheme not in ("data", "blob") and not own:
            problems.append(f"request to another origin: {request.url}")

    def on_console(message) -> None:
        if message.type == "error":
            problems.append(f"console error: {message.text}")

    context.expose_binding(
        "__cspViolation", lambda _, violation: problems.append(f"CSP violation: {violation}")
    )
    context.add_init_script(CSP_RECORDER)
    # Playwright answers when a page asks for a file only once somebody listens, and does not wait
    # until the browser knows. A key pressed right after that would open the browser's own dialog.
    context.on("page", lambda page: page.on("filechooser", lambda _: None))
    context.on("request", on_request)
    context.on("console", on_console)
    context.on("weberror", lambda error: problems.append(f"uncaught: {error.error}"))

    def found() -> list[str]:
        # What a page told before it answers has arrived.
        for page in context.pages:
            with suppress(PlaywrightError):
                page.evaluate("0")
        return problems

    return found


@pytest.fixture(autouse=True)
def storage(request, context: BrowserContext, browser_name: str) -> None:
    """Every test can keep projects in its browser, except those marked `real_storage`."""
    if not request.node.get_closest_marker("real_storage"):
        _keep_projects(context, browser_name)


@pytest.fixture(autouse=True)
def pages_stay_clean(request, context: BrowserContext, app_url: str) -> Iterator[None]:
    if request.node.get_closest_marker("expects_violations"):
        yield
        return
    found = _watch(context, app_url)
    yield
    _expect_none(request, context, found())


def _expect_none(request, context: BrowserContext, problems: list[str]) -> None:
    if problems:
        request.node.stash[SAID] = _texts(context)
    assert not problems, "\n".join(problems)


@pytest.fixture
def new_browser(
    request, browser: Browser, browser_name: str, app_url: str
) -> Iterator[Callable[[], Page]]:
    """Makes a page in a browser of its own, as on somebody else's computer. What a test says of
    its browser (`real_storage`, `expects_violations`) goes for these too."""
    made: list[tuple[BrowserContext, Callable[[], list[str]]]] = []
    marked = request.node.get_closest_marker

    def make() -> Page:
        context = browser.new_context()
        made.append((context, lambda: []))
        if not marked("real_storage"):
            _keep_projects(context, browser_name)
        if not marked("expects_violations"):
            made[-1] = (context, _watch(context, app_url))
        return context.new_page()

    try:
        yield make
        for context, found in made:
            _expect_none(request, context, found())
    finally:
        for context, _ in made:
            context.close()


@pytest.fixture
def ana_and_bo(page: Page, new_browser: Callable[[], Page], app_url: str) -> tuple[Page, Page]:
    """Ana's browser and Bo's, each with a copy of the project that both have coded so far."""
    bo = new_browser()
    for browser, name in [(page, "Ana"), (bo, "Bo")]:
        open_fixture(browser, app_url, name)
        choose_layout(browser, "table")
    return page, bo
