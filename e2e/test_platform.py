"""Browser behavior the design relies on (docs/ROADMAP.md M0, spikes S2 and S3).

These tests do not exercise the app. They pin assumptions about the browser engines, so
that an engine update which breaks one fails here, by name, before it breaks the app.
"""

from pathlib import Path

import pytest
from playwright.sync_api import BrowserContext, Page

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
    "Playwright's Linux WebKit build has no Storage or File System API "
    "(docs/ROADMAP.md, open problems)"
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


def test_s2_directory_input_reads_a_project_folder(
    page: Page, app_url: str, tmp_path: Path
) -> None:
    """Without folder mode, the app opens a project folder through a directory file input (§10)."""
    folder = tmp_path / "my-study"
    (folder / "data").mkdir(parents=True)
    (folder / "coders").mkdir()
    (folder / "project.json").write_text('{"format":"annotation-station/project"}\n')
    (folder / "data" / "units.json").write_text("{}\n")
    (folder / "coders" / "alex-7f3a.json").write_text('{"coder":"alex-7f3a"}\n')

    page.goto(app_url)
    page.evaluate("""() => {
      const input = document.createElement("input");
      input.type = "file";
      input.id = "folder";
      input.webkitdirectory = true;
      document.body.append(input);
    }""")
    page.set_input_files("#folder", folder)
    files = page.evaluate("""async () => {
      const out = {};
      for (const f of document.getElementById("folder").files) {
        out[f.webkitRelativePath] = await f.text();
      }
      return out;
    }""")
    assert files == {
        "my-study/project.json": '{"format":"annotation-station/project"}\n',
        "my-study/data/units.json": "{}\n",
        "my-study/coders/alex-7f3a.json": '{"coder":"alex-7f3a"}\n',
    }


@pytest.mark.only_browser("chromium")
@pytest.mark.usefixtures("fake_folder")
def test_s3_fake_picker_gives_two_pages_one_folder(context: BrowserContext, app_url: str) -> None:
    """Two pages in one context act as two coders on one folder (§14.2)."""
    alex, bo = context.new_page(), context.new_page()
    alex.goto(app_url)
    bo.goto(app_url)
    alex.evaluate("""async () => {
      const folder = await window.showDirectoryPicker();
      const coders = await folder.getDirectoryHandle("coders", { create: true });
      const file = await coders.getFileHandle("alex-7f3a.json", { create: true });
      const w = await file.createWritable();
      await w.write('{"coder":"alex-7f3a"}');
      await w.close();
    }""")
    seen = bo.evaluate("""async () => {
      const folder = await window.showDirectoryPicker();
      const coders = await folder.getDirectoryHandle("coders");
      const names = [];
      for await (const [name] of coders.entries()) names.push(name);
      const file = await coders.getFileHandle("alex-7f3a.json");
      return {
        names,
        text: await (await file.getFile()).text(),
        permission: await folder.queryPermission({ mode: "readwrite" }),
      };
    }""")
    assert seen == {
        "names": ["alex-7f3a.json"],
        "text": '{"coder":"alex-7f3a"}',
        "permission": "granted",
    }
