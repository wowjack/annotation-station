"""A whole study by three people, each in a browser of their own, who only pass project files
around (SPEC §1.1): they code apart, the codebook grows together, they settle what they see
differently, and in the end all copies give the same results."""

import csv
import io
from collections.abc import Callable

from playwright.sync_api import Page, expect

from adding_units import added, choose
from helpers import (
    add_node,
    agree,
    apply,
    bring_in,
    code,
    create_project,
    edit,
    finish_merge,
    introduce,
    node,
    project_file,
    results,
    screen,
    shown_units,
    take_up,
)
from merge_screen import item, show, shown


def merge(into: Page, of: Page, came: str) -> None:
    """Takes in all that somebody did, as it is proposed."""
    take_up(into, project_file(of))
    finish_merge(into, came)
    screen(into, "Merge")


def test_three_people_code_apart_and_get_the_same_results(
    page: Page, new_browser: Callable[[], Page], app_url: str
) -> None:
    ana, bo, cy = page, new_browser(), new_browser()
    create_project(ana, app_url, "Ana", fixture="responses.csv", units=240)
    add_node(ana, "group", "Feelings")
    add_node(ana, "code", "Frustration", inside="Feelings")
    apply(ana, "Frustration", "r2", "r3", "r4")
    first = project_file(ana)
    for browser, name in [(bo, "Bo"), (cy, "Cy")]:
        bring_in(browser, app_url, first)
        introduce(browser, name)

    # Everybody codes on their own, and builds on the codebook.
    add_node(bo, "code", "Relief", inside="Feelings")
    apply(bo, "Frustration", "r2", "r3")
    apply(bo, "Relief", "r5")
    add_node(cy, "code", "relief", inside="Feelings")
    add_node(cy, "code", "Boredom")
    edit(cy, "Frustration", "Name", "Annoyance")
    apply(cy, "Annoyance", "r2")
    apply(cy, "relief", "r5")
    apply(cy, "Boredom", "r6")

    # Ana brings it together. Bo and Cy both made a code for relief: it becomes one.
    merge(ana, bo, "5 changes came in.")
    take_up(ana, project_file(cy))
    expect(item(ana, "Same as yours")).to_have_count(1)
    show(ana, "Codings")
    item(ana, "Boredom").click()
    ana.keyboard.press("l")
    shown(ana).get_by_label("A note for Cy").fill("This is about the course, not a feeling.")
    finish_merge(ana, "and 1 was left out.")
    screen(ana, "Merge")
    for name, times in {"Annoyance": 1, "Relief": 1, "relief": 0, "Boredom": 1}.items():
        expect(node(ana, name)).to_have_count(times)

    # With the new codes in mind, Ana goes through her units again.
    ana.get_by_role("button", name="What changed…").click()
    ana.get_by_role("button", name="Go through the units").click()
    assert shown_units(ana) == ["r2", "r3", "r4"]
    ana.keyboard.press("s")
    ana.keyboard.press("ArrowDown")
    ana.keyboard.press("s")
    ana.keyboard.press("ArrowDown")
    code(ana, "Relief").click()
    expect(ana.get_by_test_id("recheck-count")).to_have_count(0)
    ana.get_by_role("button", name="Show all").click()

    # The others take over what Ana made of it.
    for browser in (bo, cy):
        merge(browser, ana, "came in.")
    assert results(ana) == results(bo) == results(cy)

    # Cy does not give in and adds another answer, Bo settles another unit, and each takes a file
    # from the next one.
    screen(cy, "Project info")
    cy.get_by_role("button", name="Bring back Cy's work on 1 unit").click()
    screen(cy, "Project info")
    late = "P9,Q1,2026-04-01 10:00,It works at last."
    choose(cy, f"participant,question,timestamp,response\n{late}\n")
    cy.get_by_role("button", name="Add 1 unit", exact=True).click()
    added(cy, "1 unit was added")
    screen(cy, "Project info")
    cy.keyboard.press("/")
    cy.keyboard.type("It works at last.")
    expect(cy.get_by_test_id("unit")).to_have_count(1)
    [new] = shown_units(cy)
    apply(cy, "Relief", new)
    agree(bo, "r2", "Bo")
    merge(bo, cy, "3 changes came in.")
    merge(ana, bo, "4 changes came in.")
    merge(cy, ana, "1 change came in.")
    made = results(ana)
    assert made == results(bo) == results(cy)
    rows = csv.DictReader(io.StringIO(made["codes.csv"].decode("utf-8-sig")))
    assert {(row["unit_id"], row["coder"].split("-")[0], row["code"]) for row in rows} == {
        *((unit, "ana", "Annoyance") for unit in ["r2", "r3", "r4"]),
        ("r4", "ana", "Relief"),
        *((unit, "bo", "Annoyance") for unit in ["r2", "r3"]),
        ("r5", "bo", "Relief"),
        ("r2", "cy", "Annoyance"),
        ("r5", "cy", "Relief"),
        ("r6", "cy", "Boredom"),
        (new, "cy", "Relief"),
        ("r2", "consensus", "Annoyance"),
    }
