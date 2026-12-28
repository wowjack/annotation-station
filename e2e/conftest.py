"""Shared fixtures for the end-to-end tests.

The app is served from `web/dist` with `vite preview`; `just e2e` builds it first.

Every test fails if a page in its browser context logs an error, throws, violates the
Content-Security-Policy, or requests anything from another origin (SECURITY.md §6.2).
"""

import os
import socket
import subprocess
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

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "web"
FAKE_OPFS = Path(__file__).parent / "fake_opfs.js"
BASE_PATH = "/annotation-station/"  # Vite's `base` (web/vite.config.ts)

# Many browsers share the machine, which can be a slow one. What does not happen fails all the same.
expect.set_options(timeout=15_000)

# Playwright injects init scripts itself, so the page's policy does not block this one.
CSP_RECORDER = """
window.__cspViolations = [];
document.addEventListener("securitypolicyviolation", (e) => {
  window.__cspViolations.push(`${e.effectiveDirective} blocked ${e.blockedURI || "inline"}`);
});
"""


def _free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _serve() -> tuple[subprocess.Popen, str]:
    """Serves the built app; returns the server and the app's address."""
    if not (WEB / "dist" / "index.html").is_file():
        raise pytest.UsageError("web/dist is missing: run `just build`, or use `just e2e`")
    port = _free_port()
    server = subprocess.Popen(
        ["npx", "vite", "preview", "--host", "127.0.0.1", "--port", str(port), "--strictPort"],
        cwd=WEB,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    url = f"http://127.0.0.1:{port}{BASE_PATH}"
    deadline = time.monotonic() + 30
    while True:
        if server.poll() is not None:
            stderr = server.stderr.read().decode() if server.stderr else ""
            raise pytest.UsageError(f"vite preview exited with {server.returncode}: {stderr}")
        try:
            with urllib.request.urlopen(url, timeout=1):
                return server, url
        except OSError:
            if time.monotonic() > deadline:
                _stop(server)
                raise pytest.UsageError("vite preview did not answer within 30 s") from None
            time.sleep(0.2)


def _stop(server: subprocess.Popen) -> None:
    server.terminate()
    server.wait(timeout=10)


# When tests run in parallel (pytest-xdist), all workers use one server, which the process that
# hands out the tests runs: Vite serves a project once at a time.
SERVED = pytest.StashKey[tuple[subprocess.Popen, str]]()


@pytest.hookimpl(optionalhook=True)
def pytest_configure_node(node) -> None:
    if SERVED not in node.config.stash:
        node.config.stash[SERVED] = _serve()
    node.workerinput["app_url"] = node.config.stash[SERVED][1]


def pytest_unconfigure(config: pytest.Config) -> None:
    if SERVED in config.stash:
        _stop(config.stash[SERVED][0])


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    """Reports what the pages said when a test failed, which can be more than it asked for."""
    report = yield
    context = getattr(item, "funcargs", {}).get("context")
    if report.when == "call" and report.failed and context is not None:
        for page in [page for context in context.browser.contexts for page in context.pages]:
            with suppress(PlaywrightError):
                text = page.locator("body").inner_text(timeout=1_000)
                report.sections.append((f"Text of the page {page.url}", text))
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
    app_host = urlsplit(app_url).netloc
    problems: list[str] = []

    def on_request(request) -> None:
        url = urlsplit(request.url)
        if url.scheme not in ("data", "blob") and url.netloc != app_host:
            problems.append(f"request to another origin: {request.url}")

    def on_console(message) -> None:
        if message.type == "error":
            problems.append(f"console error: {message.text}")

    context.add_init_script(CSP_RECORDER)
    # Playwright answers when a page asks for a file only once somebody listens, and does not wait
    # until the browser knows. A key pressed right after that would open the browser's own dialog.
    context.on("page", lambda page: page.on("filechooser", lambda _: None))
    context.on("request", on_request)
    context.on("console", on_console)
    context.on("weberror", lambda error: problems.append(f"uncaught: {error.error}"))

    def found() -> list[str]:
        for page in context.pages:
            if not page.is_closed() and page.url.startswith(app_url):
                problems.extend(
                    f"CSP violation: {v}" for v in page.evaluate("window.__cspViolations ?? []")
                )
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
    problems = found()
    assert not problems, "\n".join(problems)


@pytest.fixture
def new_browser(browser: Browser, browser_name: str, app_url: str) -> Iterator[Callable[[], Page]]:
    """Makes a page in a browser of its own, as on somebody else's computer."""
    made: list[tuple[BrowserContext, Callable[[], list[str]]]] = []

    def make() -> Page:
        context = browser.new_context()
        _keep_projects(context, browser_name)
        made.append((context, _watch(context, app_url)))
        return context.new_page()

    yield make
    problems = [problem for _, found in made for problem in found()]
    for context, _ in made:
        context.close()
    assert not problems, "\n".join(problems)
