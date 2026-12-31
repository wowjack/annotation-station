"""Browser behavior the design relies on (web/ARCHITECTURE.md §10 and §14.2).

These tests do not exercise the app. They pin assumptions about the browser engines, so
that an engine update which breaks one fails here, by name, before it breaks the app.
"""

import pytest
from playwright.sync_api import Page

pytestmark = pytest.mark.real_storage

WRITE_THEN_READ_BEFORE_AND_AFTER_CLOSE = """async () => {
  const root = await navigator.storage.getDirectory();
  const file = await root.getFileHandle("coder.json", { create: true });
  const read = async () => (await file.getFile()).text();

  let w = await file.createWritable();
  await w.write("old");
  await w.close();

  w = await file.createWritable();
  await w.write("new content");
  const beforeClose = await read();
  await w.close();
  const afterClose = await read();

  w = await file.createWritable();
  await w.write("discarded");
  await w.abort();
  const afterAbort = await read();

  return { beforeClose, afterClose, afterAbort };
}"""


WEBKIT_HAS_NO_OPFS = (
    "Playwright's Linux WebKit build has no Storage or File System API (web/ARCHITECTURE.md §10)"
)


@pytest.mark.skip_browser("webkit", reason=WEBKIT_HAS_NO_OPFS)
def test_opfs_writable_replaces_whole_file_on_close(page: Page, app_url: str) -> None:
    """Readers see the old or the new content, never a partial write (§4.2, §10)."""
    page.goto(app_url)
    result = page.evaluate(WRITE_THEN_READ_BEFORE_AND_AFTER_CLOSE)
    assert result == {
        "beforeClose": "old",
        "afterClose": "new content",
        "afterAbort": "new content",
    }


@pytest.mark.only_browser("webkit")
def test_webkit_build_still_lacks_opfs(page: Page, app_url: str) -> None:
    """If this fails, WebKit gained OPFS: un-skip the test above and drop fake_opfs.js."""
    page.goto(app_url)
    assert page.evaluate("[typeof navigator.storage, typeof FileSystemDirectoryHandle]") == [
        "undefined",
        "undefined",
    ]


TWO_LOCKS = """async () => {
  const seen = [];
  const take = (name, hold) => navigator.locks.request(name, { ifAvailable: true }, (lock) => {
    seen.push(lock === null ? "taken" : "free");
    return hold;
  });
  let letGo;
  const first = take("a project", new Promise((resolve) => { letGo = resolve; }));
  while (seen.length === 0) await new Promise((resolve) => setTimeout(resolve));
  await take("a project");
  await take("another project");
  letGo();
  await first;
  await take("a project");
  return seen;
}"""


def test_a_lock_is_held_until_its_promise_settles(page: Page, app_url: str) -> None:
    """One tab per project (§5.1): whoever comes later is told at once, and does not wait."""
    page.goto(app_url)
    assert page.evaluate(TWO_LOCKS) == ["free", "taken", "free", "free"]
