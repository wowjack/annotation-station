"""Shared fixtures for the end-to-end tests.

The app is served from `web/dist` with `vite preview`; `just e2e` builds it first.

Every test fails if a page in its browser context logs an error, throws, violates the
Content-Security-Policy, or requests anything from another origin (SECURITY.md §6.2).
"""

import socket
import subprocess
import time
import tomllib
import urllib.request
from collections.abc import Iterator
from pathlib import Path
from urllib.parse import urlsplit

import pytest
from playwright.sync_api import BrowserContext

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "web"
FAKE_OPFS = Path(__file__).parent / "fake_opfs.js"
BASE_PATH = "/annotation-station/"  # Vite's `base` (web/vite.config.ts)

# Playwright injects init scripts itself, so the page's policy does not block this one.
CSP_RECORDER = """
window.__cspViolations = [];
document.addEventListener("securitypolicyviolation", (e) => {
  window.__cspViolations.push(`${e.effectiveDirective} blocked ${e.blockedURI || "inline"}`);
});
"""

# Replaces the system folder picker with a directory in the origin-private file system,
# which has the same API as a picked folder. Pages of one browser context share it, so two
# pages act as two coders on one project folder (web/ARCHITECTURE.md §14.2).
FAKE_FOLDER_PICKER = """
window.showDirectoryPicker = async () => {
  const root = await navigator.storage.getDirectory();
  return root.getDirectoryHandle("e2e-project", { create: true });
};
"""


def _free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


@pytest.fixture(scope="session")
def app_url() -> Iterator[str]:
    if not (WEB / "dist" / "index.html").is_file():
        pytest.fail("web/dist is missing: run `just build`, or use `just e2e`")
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
            pytest.fail(f"vite preview exited with {server.returncode}: {stderr}")
        try:
            with urllib.request.urlopen(url, timeout=1):
                break
        except OSError:
            if time.monotonic() > deadline:
                server.kill()
                pytest.fail("vite preview did not answer within 30 s")
            time.sleep(0.2)
    yield url
    server.terminate()
    server.wait(timeout=10)


@pytest.fixture(scope="session")
def core_version() -> str:
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text())
    return cargo["workspace"]["package"]["version"]


@pytest.fixture
def fake_folder(context: BrowserContext) -> None:
    """Make `showDirectoryPicker` return a shared OPFS directory in this context."""
    context.add_init_script(FAKE_FOLDER_PICKER)


@pytest.fixture
def working_copies(context: BrowserContext, browser_name: str) -> None:
    """Lets projects be kept in the browser: Playwright's WebKit needs a stand-in for OPFS."""
    if browser_name == "webkit":
        context.add_init_script(path=FAKE_OPFS)


@pytest.fixture(autouse=True)
def pages_stay_clean(request, context: BrowserContext, app_url: str) -> Iterator[None]:
    if request.node.get_closest_marker("expects_violations"):
        yield
        return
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
    context.on("request", on_request)
    context.on("console", on_console)
    context.on("weberror", lambda error: problems.append(f"uncaught: {error.error}"))
    yield
    for page in context.pages:
        if not page.is_closed() and page.url.startswith(app_url):
            problems.extend(
                f"CSP violation: {v}" for v in page.evaluate("window.__cspViolations ?? []")
            )
    assert not problems, "\n".join(problems)
