# Changelog

What changed in each release. Version numbers follow [`docs/VERSIONING.md`](docs/VERSIONING.md).

## 1.1.0

A calmer look, and many fixes. The file formats are the same, so everyone's projects open as they
are. Three rules that [`docs/FORMATS.md`](docs/FORMATS.md) left open are now fixed. They can change
what a project shows or counts:

- If all codes of a coding were deleted in its codebook, the unit does not count as coded when
  another codebook is looked at, either.
- Comments that answer each other in a circle, which the app never writes, are one thread. The
  earliest of them begins it.
- When two people rename codes that have the same name, the later renaming decides which of them the
  data's own column of codes means.

### Look

- A new theme, "Slate and paper", is the usual one: a pale page, on which buttons, borders and cards
  stand out. The earlier one is still there as "Slate and sand", and colors chosen in Settings stay.
- What is current, chosen or pressed has a tint of the accent color.
- What differs or needs a look is marked in clay, which is not mistaken for a code's color as easily
  as the amber was.
- In the light, main buttons always have white text, on an accent as dark as that needs. In the dark,
  borders and controls are no longer brownish.

### Merging

- When a file is merged, every copy ends up with the same project in cases where they could differ:
  codebooks that somebody else deleted or locked, names in the column of codes, and long chains of
  merged codes.
- Whoever codes independently no longer learns anything from a file about units that they have not
  coded yet.
- A name or description that is written anew counts as it is typed. While a name is empty, nothing
  is decided.
- A merge for later that can no longer be read can be discarded.
- Copying and merging codebooks keeps every code where it is shown, and asks only about what both
  sides changed.

### Projects and files

- The app is more careful with files that are damaged or made to harm: archives with odd paths or
  very large contents, tables full of errors or empty rows, repeated keys and missing values.
- Large tables and deeply nested codebooks open faster.
- If the browser refuses to store something, nothing is lost or forgotten, and leaving asks first.
- Choosing another file while one is still being read, or cancelling, no longer brings the first one
  back.
- Comparing texts notices a line break that differs at the very end.

### Screens

- When something is refused, the dialog that asked for it says so.
- Keys no longer move through the units behind an open menu.
- Numbers in the options of an import can be cleared and typed anew.
- If the app stops because of an error, it always says so and offers the project for download.
- A computer's clock that is a few minutes ahead is no longer said to be "0 hours" ahead.

## 1.0.0

The first release. A team codes its data apart, everyone in their own copy of the project, and
brings the copies together by merging them: each change that comes in can be looked at, taken in or
left out. [`README.md`](README.md#what-it-does) lists what the app does.
