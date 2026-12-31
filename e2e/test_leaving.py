"""Closing a project, letting somebody else go on and coming back to it, whatever happens at that
moment: nothing is asked of a project that is not open any more, and nobody loses anything unasked
(web/ARCHITECTURE.md §5, §7)."""

import re
from collections.abc import Callable

import pytest
from playwright.sync_api import Dialog, Page, expect

from adding_units import added, choose, start
from helpers import (
    FAILING_WRITES,
    add_node,
    choose_coder,
    create_project,
    join_as,
    leave,
    open_merge,
    saved,
)


def test_whoever_leaves_right_after_typing_is_not_searched_for(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    # Both at once: the search begins a moment after the last key.
    page.evaluate("""() => {
      const search = document.querySelector("input[type=search]");
      search.value = "loops";
      search.dispatchEvent(new InputEvent("input", { bubbles: true }));
      for (const button of document.querySelectorAll("header button"))
        if (button.textContent.trim() === "Close project") button.click();
    }""")
    expect(page.get_by_test_id("project")).to_be_visible()
    page.wait_for_timeout(300)  # any error by then fails the test
    page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")
    expect(page.get_by_test_id("unit")).to_have_count(3)


def test_escape_ends_a_search_that_has_not_begun(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    page.keyboard.press("/")
    search = page.get_by_label("Search", exact=True)
    expect(search).to_be_focused()
    page.evaluate("""() => {
      const search = document.activeElement;
      search.value = "loops";
      search.dispatchEvent(new InputEvent("input", { bubbles: true }));
      search.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    }""")
    page.wait_for_timeout(300)
    expect(search).to_have_value("")
    expect(page.get_by_test_id("unit")).to_have_count(3)
    expect(page.get_by_test_id("match-count")).to_have_count(0)


def test_clicking_twice_leaves_once(page: Page, app_url: str) -> None:
    create_project(page, app_url)
    page.get_by_role("button", name="Switch coder").dblclick()
    choose_coder(page, "Alex")
    page.get_by_role("button", name="Close project").dblclick()
    expect(page.get_by_test_id("project")).to_be_visible()
    page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")


def test_a_project_that_another_tab_takes_meanwhile_is_closed_here(
    page: Page, app_url: str
) -> None:
    create_project(page, app_url)
    add_node(page, "code", "Joy")
    saved(page)
    # Between closing it for one coder and opening it for the next.
    page.evaluate("""() => {
      const { request } = navigator.locks;
      navigator.locks.request = (name, options, run) => {
        navigator.locks.request = request;
        return Promise.resolve(run(null));
      };
    }""")
    page.get_by_role("button", name="Switch coder").click()
    expect(page.get_by_role("alert")).to_contain_text("open in another tab")
    expect(page.get_by_role("heading", name="Annotation Station")).to_be_visible()
    # Once something else was done, that is no news any more.
    with page.expect_download():
        page.get_by_role("button", name="Download reflections").click()
    expect(page.get_by_role("alert")).to_have_count(0)
    page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")
    expect(page.get_by_test_id("node")).to_have_count(1)


@pytest.mark.parametrize("button", ["Close project", "Switch coder"])
def test_one_is_asked_before_unsaved_changes_are_lost(
    page: Page, app_url: str, button: str
) -> None:
    create_project(page, app_url)
    page.evaluate(FAILING_WRITES)
    add_node(page, "code", "Joy")
    expect(page.get_by_test_id("banner-not-saved")).to_be_visible()

    def answer(how: Callable[[Dialog], None]) -> None:
        page.once("dialog", how)
        with page.expect_event("dialog") as asked:
            page.get_by_role("button", name=button).click()
        assert "Leave anyway and lose them?" in asked.value.message

    answer(lambda dialog: dialog.dismiss())
    expect(page.get_by_test_id("node")).to_have_count(1)
    answer(lambda dialog: dialog.accept())
    if button == "Close project":
        page.get_by_role("button", name="Open reflections").click()
    choose_coder(page, "Alex")
    expect(page.get_by_test_id("node")).to_have_count(0)


def test_somebody_who_came_later_says_who_they_are_after_going_back(
    page: Page, app_url: str
) -> None:
    start(page, app_url)
    choose(page, "id,text\nc,three\n")
    page.get_by_role("button", name="Add 1 unit", exact=True).click()
    added(page, "1 unit was added")
    join_as(page, "Bo")
    open_merge(page)
    page.get_by_role("button", name=re.compile("^Go back to")).click()
    page.get_by_role("dialog").get_by_role("button", name="Go back").click()
    # There is no Bo in the project as it was then.
    expect(page.get_by_role("heading", name="Who are you?")).to_be_visible()
    expect(page.get_by_label("Bo")).to_have_count(0)
    choose_coder(page, "Ana")
    expect(page.get_by_test_id("unit")).to_have_count(2)
    leave(page)
