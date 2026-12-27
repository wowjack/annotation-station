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
def test_s2_opfs_writable_replaces_whole_file_on_close(page: Page, app_url: str) -> None:
    """Readers see the old or the new content, never a partial write (§4.2, §10)."""
    page.goto(app_url)
    result = page.evaluate(WRITE_THEN_READ_BEFORE_AND_AFTER_CLOSE)
    assert result == {
        "beforeClose": "old",
        "afterClose": "new content",
        "afterAbort": "new content",
    }


@pytest.mark.only_browser("webkit")
def test_s2_webkit_build_still_lacks_opfs(page: Page, app_url: str) -> None:
    """If this fails, WebKit gained OPFS: un-skip the test above and revisit M9's plan."""
    page.goto(app_url)
    assert page.evaluate("[typeof navigator.storage, typeof FileSystemDirectoryHandle]") == [
        "undefined",
        "undefined",
    ]
