# My collections (1.5.0)

Date: 2026-12-04. Status: design approved by the owner in chat ("write the plan").

## Intent
Let people group families their own way (per client, per project) and turn a whole group on or off. Free, offline, no measurable speed cost.

## Design
- A collection is a named set of **families**; a family may be in several.
- Sidebar group "My collections" under the built-in "Collections", with counts and "New collection".
- Add and remove from the details panel ("Add to collection") and from a right-click on a list row or grid card.
- Choosing one filters list and grid; search, preview text and the existing bulk Turn on / Turn off work inside it.
- Rename and delete from a right-click on the sidebar row; delete asks first and never touches font files.
- Saved in `collections.tsv` in the app data folder, written through a temp file. A file that exists but cannot be read is never overwritten.
- A family that is not found stays saved and comes back with its files.
- Empty and duplicate names (ignoring case) are refused.

## Approaches
1. **Named sets of families in a text file (chosen).** No dependency, reuses the filter and bulk bar.
2. Free-form tags: needs multi-filter UI; several collections per family already covers the need.
3. A database: new dependency, no room in the binary budget.

## Non-goals
Tags, drag and drop, export or sharing, importing FontBase collections, smart (rule-based) collections.
